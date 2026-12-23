import { afterEach, beforeEach, expect, test, vi } from 'vite-plus/test';

import { MinimapQueue } from '../../../src/score/utils/minimapQueue.ts';

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

test('continuous motion defers new work until 120 ms after the last input', async () => {
  const queue = new MinimapQueue();
  const work = vi.fn(async () => new Blob());
  queue.pause();
  const task = queue.add(new AbortController().signal, () => true, work);
  await vi.advanceTimersByTimeAsync(110);
  queue.pause();
  await vi.advanceTimersByTimeAsync(119);
  expect(work).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  await task;
  expect(work).toHaveBeenCalledTimes(1);
});

test('the final visible pages precede neighbours and discarded pages never run', async () => {
  const queue = new MinimapQueue();
  const order: number[] = [];
  const controllers = [new AbortController(), new AbortController(), new AbortController()];
  let visible = 0;
  queue.pause();
  const tasks = controllers.map((controller, i) =>
    queue.add(
      controller.signal,
      () => i === visible,
      async () => {
        order.push(i);
        return new Blob();
      },
    ),
  );
  const complete = Promise.allSettled(tasks);
  controllers[1]!.abort();
  visible = 2;
  await vi.advanceTimersByTimeAsync(120);
  await complete;
  expect(order).toEqual([2, 0]);
});

test('interrupting active work retries only if still subscribed', async () => {
  const queue = new MinimapQueue();
  const controller = new AbortController();
  const work = vi
    .fn<(signal: AbortSignal) => Promise<Blob>>()
    .mockResolvedValue(new Blob())
    .mockImplementationOnce(
      (signal) =>
        new Promise((_, reject) => signal.addEventListener('abort', () => reject(signal.reason))),
    );
  const result = queue.add(controller.signal, () => true, work);
  await vi.advanceTimersByTimeAsync(0);
  queue.pause();
  expect(work.mock.calls[0]![0].aborted).toBe(true);
  await vi.advanceTimersByTimeAsync(120);
  expect(await result).toBeInstanceOf(Blob);
  expect(work).toHaveBeenCalledTimes(2);
});

test('a failed active job releases the only slot for the next pane', async () => {
  const queue = new MinimapQueue();
  const signal = new AbortController().signal;
  const order: string[] = [];
  const first = queue.add(
    signal,
    () => true,
    async () => {
      order.push('start');
      await Promise.resolve();
      order.push('end');
      throw Error('decode');
    },
  );
  const next = queue.add(
    signal,
    () => true,
    async () => {
      order.push('next');
      return new Blob();
    },
  );
  await expect(first).rejects.toThrow('decode');
  await next;
  expect(order).toEqual(['start', 'end', 'next']);
});

test('unmount during a pause never retries a cancelled decode', async () => {
  const queue = new MinimapQueue();
  const controller = new AbortController();
  const work = vi.fn(
    (signal: AbortSignal) =>
      new Promise<Blob>((_, reject) =>
        signal.addEventListener('abort', () => reject(signal.reason)),
      ),
  );
  const task = queue.add(controller.signal, () => true, work);
  await vi.advanceTimersByTimeAsync(0);
  queue.pause();
  controller.abort();
  await expect(task).rejects.toMatchObject({ name: 'AbortError' });
  await vi.advanceTimersByTimeAsync(250);
  expect(work).toHaveBeenCalledTimes(1);
});

test('visible tasks from the same commit run before earlier prefetches', async () => {
  const queue = new MinimapQueue();
  const signal = new AbortController().signal;
  const order: string[] = [];
  const render = async (label: string) => {
    order.push(label);
    return new Blob();
  };
  await Promise.all([
    queue.add(
      signal,
      () => false,
      () => render('neighbour'),
    ),
    queue.add(
      signal,
      () => true,
      () => render('visible'),
    ),
  ]);
  expect(order).toEqual(['visible', 'neighbour']);
});

const SETTLE_MS = 120;

interface Job {
  visible: () => boolean;
  run: (signal: AbortSignal) => Promise<Blob>;
  resolve: (value: Blob) => void;
  reject: (error: unknown) => void;
}

/** One interruptible thumbnail slot shared by all score panes. */
export class MinimapQueue {
  private readonly waiting = new Set<Job>();
  private active?: { job: Job; controller: AbortController };
  private timer?: ReturnType<typeof setTimeout>;

  /** Interrupt cooperative SVG work and retry only jobs still mounted after motion. */
  pause() {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = undefined;
      this.drain();
    }, SETTLE_MS);
    this.active?.controller.abort();
  }

  add(signal: AbortSignal, visible: Job['visible'], run: Job['run']) {
    if (signal.aborted) return Promise.reject<Blob>(signal.reason);
    return new Promise<Blob>((resolve, reject) => {
      const job: Job = {
        visible,
        run,
        resolve(value) {
          signal.removeEventListener('abort', cancel);
          resolve(value);
        },
        reject(error) {
          signal.removeEventListener('abort', cancel);
          reject(error);
        },
      };
      const cancel = () => {
        this.waiting.delete(job);
        if (this.active?.job === job) this.active.controller.abort();
        reject(signal.reason);
      };
      signal.addEventListener('abort', cancel, { once: true });
      this.waiting.add(job);
      // Include every subscription from this React commit before picking a page.
      if (this.waiting.size === 1) queueMicrotask(() => this.drain());
    });
  }

  private drain() {
    if (this.active || this.timer !== undefined) return;
    const jobs = [...this.waiting];
    const job = jobs.find((item) => item.visible()) ?? jobs[0];
    if (!job) return;
    const controller = new AbortController();
    this.active = { job, controller };
    // Keep the job in the set until completion. A pause cancels this attempt,
    // whereas unmounting removes the subscription entirely.
    void this.execute(job, controller);
  }

  private async execute(job: Job, controller: AbortController) {
    try {
      const value = await job.run(controller.signal);
      if (this.waiting.delete(job)) job.resolve(value);
    } catch (error) {
      if (!controller.signal.aborted && this.waiting.delete(job)) job.reject(error);
    } finally {
      this.active = undefined;
      this.drain();
    }
  }
}

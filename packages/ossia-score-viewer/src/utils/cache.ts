/** Small insertion-ordered LRU used for immutable resources. */
export class LruCache<K, V> {
  private readonly values = new Map<K, V>();
  private readonly limit: number;
  private size = 0;
  private byteLimit: number;
  private readonly bytes: (value: V) => number;

  constructor(limit: number, byteLimit = Infinity, bytes: (value: V) => number = () => 0) {
    this.limit = limit;
    this.byteLimit = byteLimit;
    this.bytes = bytes;
  }

  has(key: K) {
    return this.values.has(key);
  }

  /** Read a prefetched value without changing its eviction order. */
  peek(key: K) {
    return this.values.get(key);
  }

  /** Apply a new storage budget immediately, retaining the most recent entries. */
  setByteLimit(limit: number) {
    this.byteLimit = limit;
    this.trim();
  }

  get(key: K) {
    const value = this.values.get(key);
    if (value === undefined) return undefined;
    this.values.delete(key);
    this.values.set(key, value);
    return value;
  }

  set(key: K, value: V) {
    const previous = this.values.get(key);
    if (previous !== undefined) this.size -= this.bytes(previous);
    this.values.delete(key);
    this.values.set(key, value);
    this.size += this.bytes(value);
    this.trim();
  }

  private trim() {
    while (this.values.size > this.limit || this.size > this.byteLimit) {
      const oldest = this.values.keys().next();
      if (oldest.done) break;
      this.size -= this.bytes(this.values.get(oldest.value)!);
      this.values.delete(oldest.value);
    }
  }
}

/** Share pending work and allow failed requests to be retried. */
export function cachedRequest<T>(
  requests: Map<string, Promise<T>>,
  key: string,
  load: () => Promise<T>,
) {
  const existing = requests.get(key);
  if (existing) return existing;
  const request = load().finally(() => {
    if (requests.get(key) === request) requests.delete(key);
  });
  requests.set(key, request);
  return request;
}

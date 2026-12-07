export function describe(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === 'string') return error;
  if (error && typeof error === 'object' && 'message' in error) return String(error.message);
  return JSON.stringify(error) ?? String(error);
}

export function describeModelError(error: unknown, incompatibleBackend: string): string {
  if (
    error &&
    typeof error === 'object' &&
    'detail' in error &&
    error.detail &&
    typeof error.detail === 'object' &&
    'reason' in error.detail &&
    error.detail.reason === 'model-backend-incompatible'
  )
    return incompatibleBackend;
  return describe(error);
}

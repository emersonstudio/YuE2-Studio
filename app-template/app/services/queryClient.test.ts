import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, requestJson } from './queryClient';

describe('requestJson', () => {
  const originalFetch = globalThis.fetch;

  afterEach(() => {
    globalThis.fetch = originalFetch;
  });

  it('parses structured JSON errors from Axum AppError responses', async () => {
    globalThis.fetch = vi.fn().mockResolvedValue(
      new Response(
        JSON.stringify({
          code: 'bad_request',
          message: 'Item title cannot be empty.',
        }),
        { status: 400, headers: { 'Content-Type': 'application/json' } },
      ),
    );

    await expect(requestJson('/v1/items')).rejects.toMatchObject({
      name: 'ApiError',
      status: 400,
      code: 'bad_request',
      message: 'Item title cannot be empty.',
    } satisfies Partial<ApiError>);
  });

  it('returns undefined cleanly on 204 No Content', async () => {
    globalThis.fetch = vi.fn().mockResolvedValue(new Response(null, { status: 204 }));
    await expect(requestJson<void>('/v1/items/123', { method: 'DELETE' })).resolves.toBeUndefined();
  });
});

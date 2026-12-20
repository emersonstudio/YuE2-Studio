import { describe, expect, it } from 'vitest';
import { isServicePath, resolveApiBase } from './apiBase';

describe('apiBase resolution', () => {
  it('uses verified desktop port when injected by Tauri shell', () => {
    expect(resolveApiBase(8891, undefined, { protocol: 'http:', hostname: 'tauri.localhost' })).toEqual({
      apiBase: 'http://127.0.0.1:8891',
      blocked: false,
    });
  });

  it('fails closed when desktop shell injects null port', () => {
    expect(resolveApiBase(null, undefined, { protocol: 'http:', hostname: 'tauri.localhost' })).toEqual({
      apiBase: '',
      blocked: true,
    });
  });

  it('keeps same-origin relative requests in Vite browser development', () => {
    expect(resolveApiBase(undefined, undefined, { protocol: 'http:', hostname: '127.0.0.1' })).toEqual({
      apiBase: '',
      blocked: false,
    });
  });

  it('matches only service-owned API prefixes', () => {
    expect(isServicePath('/health')).toBe(true);
    expect(isServicePath('/v1/items')).toBe(true);
    expect(isServicePath('/v1/events')).toBe(true);
    expect(isServicePath('/assets/index.js')).toBe(false);
    expect(isServicePath('/v10/other')).toBe(false);
  });
});

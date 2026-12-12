const WORKSPACE_STORAGE_KEY = 'arthasarva_workspace_id';
const THEME_STORAGE_KEY = 'arthasarva_theme';
const SESSION_LLM_KEY_STORAGE = 'arthasarva_session_llm_key';

export function getOrCreateWorkspaceId(): string {
    if (typeof window === 'undefined') {
        return '00000000-0000-4000-8000-000000000000';
    }
    const existing = window.localStorage.getItem(WORKSPACE_STORAGE_KEY);
    if (existing && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(existing)) {
        return existing;
    }
    const generated =
        typeof window.crypto?.randomUUID === 'function'
            ? window.crypto.randomUUID()
            : 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, (c) => {
                  const r = (Math.random() * 16) | 0;
                  const v = c === 'x' ? r : (r & 0x3) | 0x8;
                  return v.toString(16);
              });
    window.localStorage.setItem(WORKSPACE_STORAGE_KEY, generated);
    return generated;
}

export function getSavedTheme(): 'dark' | 'light' {
    if (typeof window === 'undefined') {
        return 'light';
    }
    const saved = window.localStorage.getItem(THEME_STORAGE_KEY);
    return saved === 'dark' ? 'dark' : 'light';
}

export function saveTheme(theme: 'dark' | 'light'): void {
    if (typeof window !== 'undefined') {
        window.localStorage.setItem(THEME_STORAGE_KEY, theme);
        document.documentElement.setAttribute('data-theme', theme);
    }
}

export function getSessionLlmKey(): string {
    if (typeof window === 'undefined') {
        return '';
    }
    return window.sessionStorage.getItem(SESSION_LLM_KEY_STORAGE) ?? '';
}

export function saveSessionLlmKey(key: string): void {
    if (typeof window === 'undefined') {
        return;
    }
    const trimmed = key.trim();
    if (trimmed) {
        window.sessionStorage.setItem(SESSION_LLM_KEY_STORAGE, trimmed);
    } else {
        window.sessionStorage.removeItem(SESSION_LLM_KEY_STORAGE);
    }
}

export function newIdempotencyKey(prefix: string): string {
    const rand =
        typeof window !== 'undefined' && typeof window.crypto?.randomUUID === 'function'
            ? window.crypto.randomUUID()
            : `${Date.now()}-${Math.random().toString(16).slice(2)}`;
    return `${prefix}-${rand}`;
}

export class ApiClientError extends Error {
    code: string;
    status: number;

    constructor(status: number, code: string, message: string) {
        super(message);
        this.status = status;
        this.code = code;
    }
}

export async function fetchApi<T>(path: string, workspaceId: string, init: RequestInit = {}): Promise<T> {
    const headers = new Headers(init.headers);
    headers.set('X-Workspace-ID', workspaceId);
    headers.set('Accept', 'application/json');
    if (init.body && !(init.body instanceof FormData) && !headers.has('Content-Type')) {
        headers.set('Content-Type', 'application/json');
    }

    const response = await fetch(path, { ...init, headers });
    const text = await response.text();
    const parsed = text ? (JSON.parse(text) as Record<string, unknown>) : {};

    if (!response.ok) {
        const err = (parsed.error ?? {}) as Record<string, unknown>;
        const code = typeof err.code === 'string' ? err.code : `HTTP_${response.status}`;
        const message =
            typeof err.message === 'string'
                ? err.message
                : typeof parsed.message === 'string'
                  ? parsed.message
                  : `Permintaan gagal dengan status ${response.status}.`;
        throw new ApiClientError(response.status, code, message);
    }

    return parsed.data as T;
}

export async function fetchDocumentBlobUrl(url: string, workspaceId: string): Promise<string> {
    const response = await fetch(url, {
        headers: {
            'X-Workspace-ID': workspaceId,
        },
    });
    if (!response.ok) {
        throw new Error('Gagal memuat berkas bukti dari volume lokal.');
    }
    const blob = await response.blob();
    return URL.createObjectURL(blob);
}

export async function downloadAuthorizedBlob(url: string, workspaceId: string, filename: string): Promise<void> {
    const response = await fetch(url, {
        headers: {
            'X-Workspace-ID': workspaceId,
        },
    });
    if (!response.ok) {
        throw new Error('Gagal mengunduh berkas batch pembayaran.');
    }
    const blob = await response.blob();
    const objectUrl = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = objectUrl;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(objectUrl);
}

export function formatIdr(amount: number): string {
    const sign = amount < 0 ? '-' : '';
    const abs = Math.abs(Math.trunc(amount));
    return `${sign}Rp ${abs.toLocaleString('id-ID')}`;
}

export type ApiKey = {
    id: string;
    name: string;
    key_prefix: string;
    created_at: string;
    last_used_at: string | null;
    rate_limit: number;
    scopes: string;
    expires_at: string | null;
    custom_rate_limit: number | null;
    include_shared: number;
    limited_items: number;
};

export type CreatedApiKey = {
    id: string;
    name: string;
    key: string;
    prefix: string;
    created_at: string;
    scopes: string;
    expires_at: string | null;
    rate_limit: number;
    custom_rate_limit: number | null;
    include_shared: number;
    limited_items: number;
};

export type KeyItemKind = 'document' | 'project' | 'folder';

export type KeyItemChoice = { kind: KeyItemKind; id: string; title: string };

export const KEY_ITEM_ICONS: Record<KeyItemKind, string> = {
    document: 'mdi:file-document-outline',
    project: 'mdi:folder-file-outline',
    folder: 'mdi:folder-outline'
};

export const API_SCOPES = [
    { id: 'render', label: 'Render', description: 'Compile Typst and LaTeX code with POST /v1/render and /v1/latex.' },
    { id: 'read', label: 'Read only', description: 'List and read your documents and projects.' },
    { id: 'review', label: 'Review', description: 'Read and add comments and suggestions.' },
    { id: 'edit', label: 'Edit', description: 'Create and change documents and projects, upload files, and accept suggestions.' },
    { id: 'git', label: 'Git', description: 'Import repositories, and pull and push linked projects.' }
];

export const EXPIRY_CHOICES = [
    { days: 0, label: 'Never' },
    { days: 7, label: 'In 7 days' },
    { days: 30, label: 'In 30 days' },
    { days: 90, label: 'In 90 days' },
    { days: 365, label: 'In 1 year' }
];

export function keyFromCreated(created: CreatedApiKey): ApiKey {
    return {
        id: created.id,
        name: created.name,
        key_prefix: created.prefix,
        created_at: created.created_at,
        last_used_at: null,
        rate_limit: created.rate_limit,
        scopes: created.scopes,
        expires_at: created.expires_at,
        custom_rate_limit: created.custom_rate_limit,
        include_shared: created.include_shared,
        limited_items: created.limited_items
    };
}

export function scopeLabels(scopes: string): string[] {
    return scopes
        .split(',')
        .map((scope) => API_SCOPES.find((known) => known.id === scope.trim())?.label ?? scope.trim())
        .filter(Boolean);
}

export function isExpired(expiresAt: string | null): boolean {
    if (!expiresAt) return false;
    return new Date(expiresAt.replace(' ', 'T') + 'Z').getTime() <= Date.now();
}

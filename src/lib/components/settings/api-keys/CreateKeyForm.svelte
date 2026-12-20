<script lang="ts">
    import { untrack } from 'svelte';
    import Icon from '@iconify/svelte/dist/OfflineIcon.svelte';
    import { inputClass, primaryButtonClass } from '#lib/ts/ui/settings';
    import { API_SCOPES, EXPIRY_CHOICES, type KeyItemChoice, type NewKeyRequest } from '#lib/ts/account/api-keys';
    import KeyItemPicker from './KeyItemPicker.svelte';

    type Props = { maxRateLimit: number; allowedScopes: string[]; allowShared: boolean; purpose?: 'key' | 'connection'; onSubmit: (request: NewKeyRequest) => Promise<void> };

    let { maxRateLimit, allowedScopes, allowShared, purpose = 'key', onSubmit }: Props = $props();

    let hasBlockedOptions = $derived(!allowShared || API_SCOPES.some((scope) => !allowedScopes.includes(scope.id)));

    const CONNECTION_DAYS = 90;

    let isConnection = $derived(purpose === 'connection');
    let name = $state('');
    let scopes = $state<string[]>(untrack(() => (purpose === 'connection' ? ['render', 'read'] : ['render'])));
    let expiresInDays = $state(untrack(() => (purpose === 'connection' ? CONNECTION_DAYS : 0)));
    let customRateLimit = $state<number | null>(null);
    let includeShared = $state(false);
    let onlyChosenItems = $state(false);
    let chosenItems = $state<KeyItemChoice[]>([]);
    let error = $state('');
    let creating = $state(false);

    let missingItems = $derived(onlyChosenItems && chosenItems.length === 0);

    function toggleScope(scope: string) {
        scopes = scopes.includes(scope) ? scopes.filter((item) => item !== scope) : [...scopes, scope];
    }

    async function submit(e: Event) {
        e.preventDefault();
        creating = true;
        error = '';
        try {
            await onSubmit({
                name: name.trim(),
                scopes,
                expires_in_days: expiresInDays || null,
                rate_limit: customRateLimit || null,
                include_shared: allowShared && includeShared,
                items: onlyChosenItems ? chosenItems.map(({ kind, id }) => ({ kind, id })) : null
            });
        } catch (problem) {
            error = (problem as Error).message || 'Network error.';
        }
        creating = false;
    }
</script>

<form onsubmit={submit} class="space-y-5 rounded-md border border-[var(--color-line)] bg-[var(--color-surface)] p-5">
    <div>
        <label for="new-key-name" class="block text-sm font-medium text-[var(--color-ink)]">{isConnection ? 'App name' : 'Key name'}</label>
        <p class="mt-0.5 text-xs text-[var(--color-ink-muted)]">{isConnection ? 'To recognise this app in your settings and in the history of your documents.' : 'A label to recognise where this key is used.'}</p>
        <input id="new-key-name" type="text" required bind:value={name} placeholder={isConnection ? 'e.g. Claude on my laptop' : 'e.g. CI pipeline'} class="{inputClass} sm:!max-w-none mt-2" />
    </div>

    <fieldset>
        <legend class="text-sm font-medium text-[var(--color-ink)]">{isConnection ? 'What the app may do' : 'Scopes'}</legend>
        <div class="mt-2 grid gap-2 sm:grid-cols-2">
            {#each API_SCOPES as scope (scope.id)}
                {@const isAllowed = allowedScopes.includes(scope.id)}
                <label class="flex {isAllowed ? 'cursor-pointer' : 'cursor-not-allowed opacity-50'} items-start gap-2 rounded-md border border-[var(--color-line)] p-3 text-sm {scopes.includes(scope.id) ? 'border-[var(--color-accent)] bg-[var(--color-accent-soft)]' : ''}">
                    <input type="checkbox" disabled={!isAllowed} checked={scopes.includes(scope.id)} onchange={() => toggleScope(scope.id)} class="mt-0.5" />
                    <span>
                        <span class="block font-medium text-[var(--color-ink)]">{scope.label}</span>
                        <span class="block text-xs text-[var(--color-ink-muted)]">{scope.description}{isAllowed ? '' : ' Turned off on this server.'}</span>
                    </span>
                </label>
            {/each}
        </div>
    </fieldset>

    <fieldset>
        <legend class="text-sm font-medium text-[var(--color-ink)]">Items</legend>
        <div class="mt-2 space-y-2 text-sm text-[var(--color-ink)]">
            <label class="flex items-center gap-2 {allowShared ? 'cursor-pointer' : 'cursor-not-allowed opacity-50'}">
                <input type="checkbox" disabled={!allowShared} bind:checked={includeShared} />
                Include items other people shared with you{allowShared ? '' : ' (turned off on this server)'}
            </label>
            <label class="flex cursor-pointer items-center gap-2">
                <input type="checkbox" bind:checked={onlyChosenItems} />
                Only allow chosen documents, projects and folders
            </label>
        </div>
        {#if onlyChosenItems}
            <KeyItemPicker bind:chosen={chosenItems} />
        {/if}
    </fieldset>

    {#if hasBlockedOptions}
        <p class="text-xs text-[var(--color-ink-muted)]">An administrator can turn on the greyed out options in Site Settings, under API Access.</p>
    {/if}

    <div class="grid gap-4 sm:grid-cols-2">
        <div>
            <label for="new-key-expiry" class="block text-sm font-medium text-[var(--color-ink)]">{isConnection ? 'Access ends' : 'Expires'}</label>
            <select id="new-key-expiry" bind:value={expiresInDays} class="{inputClass} mt-2">
                {#each EXPIRY_CHOICES as choice (choice.days)}
                    <option value={choice.days}>{choice.label}</option>
                {/each}
            </select>
        </div>
        <div>
            <label for="new-key-rate" class="block text-sm font-medium text-[var(--color-ink)]">Requests per minute</label>
            <input id="new-key-rate" type="number" min="1" max={maxRateLimit} bind:value={customRateLimit} placeholder={`Account limit (${maxRateLimit})`} class="{inputClass} mt-2" />
        </div>
    </div>

    <div class="flex items-center justify-end gap-3">
        {#if error}
            <p class="mr-auto text-xs text-[var(--color-danger)]">{error}</p>
        {/if}
        <button type="submit" disabled={creating || !name.trim() || scopes.length === 0 || missingItems} class={primaryButtonClass}>
            <Icon icon={creating ? 'mdi:loading' : 'mdi:key-plus'} class="text-base {creating ? 'animate-spin' : ''}" />
            {creating ? 'Creating...' : isConnection ? 'Allow and get a code' : 'Create key'}
        </button>
    </div>
</form>

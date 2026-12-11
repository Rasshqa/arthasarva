import { Head } from '@inertiajs/react';
import { useCallback, useEffect, useState } from 'react';

import { AgentPipelineRail } from '../components/AgentPipelineRail';
import { DocumentInbox } from '../components/DocumentInbox';
import { PixelAlertIcon, PixelPlayIcon, PixelResetIcon } from '../components/PixelIcons';
import { ProposalQueue } from '../components/ProposalQueue';
import { SakEmkmReports } from '../components/SakEmkmReports';
import {
    fetchApi,
    getOrCreateWorkspaceId,
    getSavedTheme,
    getSessionLlmKey,
    newIdempotencyKey,
    saveSessionLlmKey,
    saveTheme,
} from '../lib/api';
import type {
    AgentRunDetail,
    AgentRunRecord,
    AuditLogItem,
    BootstrapData,
    DocumentSummary,
    PeriodSummary,
    ProposalItem,
    ProposedLine,
    SakEmkmData,
    ThemeMode,
    ViewMode,
} from '../types/arthasarva';

interface WelcomeProps {
    laravelVersion: string;
}

const GOAL_PRESETS = [
    {
        label: 'Rekonsiliasi penuh & deteksi transposisi',
        value: 'Rekonsiliasi penuh nota dan mutasi bank 2026-12 serta deteksi kesalahan transposisi digit dan duplikasi.',
    },
    {
        label: 'Prioritaskan nota keyakinan < 85%',
        value: 'Periksa dokumen berkeyakinan OCR di bawah 85% dan siapkan usulan jurnal konservatif untuk pemeriksaan manusia.',
    },
    {
        label: 'Validasi pos Laba Rugi & Neraca',
        value: 'Cocokkan beban bahan baku, listrik, dan penjualan harian sebelum penguncian Neraca SAK EMKM.',
    },
] as const;

export default function Welcome({ laravelVersion }: WelcomeProps) {
    const [workspaceId] = useState<string>(() => getOrCreateWorkspaceId());
    const [theme, setTheme] = useState<ThemeMode>(() => getSavedTheme());
    const [viewMode, setViewMode] = useState<ViewMode>('plain');

    const [bootstrap, setBootstrap] = useState<BootstrapData | null>(null);
    const [documents, setDocuments] = useState<DocumentSummary[]>([]);
    const [runsCount, setRunsCount] = useState<number>(0);
    const [activeRunDetail, setActiveRunDetail] = useState<AgentRunDetail | null>(null);
    const [proposals, setProposals] = useState<ProposalItem[]>([]);
    const [auditLogs, setAuditLogs] = useState<AuditLogItem[]>([]);
    const [periods, setPeriods] = useState<PeriodSummary[]>([]);
    const [sakReport, setSakReport] = useState<SakEmkmData | null>(null);

    const [agentGoal, setAgentGoal] = useState<string>(GOAL_PRESETS[0].value);
    const [showByokPanel, setShowByokPanel] = useState<boolean>(false);
    const [byokKey, setByokKey] = useState<string>(() => getSessionLlmKey());

    const [loadingWorkspace, setLoadingWorkspace] = useState(true);
    const [workspaceError, setWorkspaceError] = useState<string | null>(null);
    const [banner, setBanner] = useState<{ kind: 'info' | 'error'; text: string } | null>(null);

    const [uploading, setUploading] = useState(false);
    const [startingRun, setStartingRun] = useState(false);
    const [resetting, setResetting] = useState(false);
    const [submittingProposalId, setSubmittingProposalId] = useState<string | null>(null);
    const [closingPeriod, setClosingPeriod] = useState(false);

    useEffect(() => {
        saveTheme(theme);
    }, [theme]);

    const jumpToSection = (sectionId: string) => {
        const el = document.getElementById(sectionId);
        if (el) {
            el.scrollIntoView({ behavior: 'smooth', block: 'start' });
        }
    };

    const loadWorkspaceData = useCallback(async () => {
        const [docs, runList, propList, logs, periodList, report] = await Promise.all([
            fetchApi<DocumentSummary[]>(`/api/v1/workspaces/${workspaceId}/documents`, workspaceId),
            fetchApi<AgentRunRecord[]>(`/api/v1/workspaces/${workspaceId}/agent-runs`, workspaceId),
            fetchApi<ProposalItem[]>(`/api/v1/workspaces/${workspaceId}/proposals?pageSize=50`, workspaceId),
            fetchApi<AuditLogItem[]>(`/api/v1/workspaces/${workspaceId}/audit-logs`, workspaceId),
            fetchApi<PeriodSummary[]>(`/api/v1/workspaces/${workspaceId}/periods`, workspaceId),
            fetchApi<SakEmkmData>(`/api/v1/workspaces/${workspaceId}/reports/sak-emkm?periodCode=2026-12`, workspaceId),
        ]);

        setDocuments(docs);
        setRunsCount(runList.length);
        setProposals(propList);
        setAuditLogs(logs);
        setPeriods(periodList);
        setSakReport(report);

        if (runList.length > 0) {
            const latest = await fetchApi<AgentRunDetail>(
                `/api/v1/workspaces/${workspaceId}/agent-runs/${runList[0].id}`,
                workspaceId,
            );
            setActiveRunDetail(latest);
        } else {
            setActiveRunDetail(null);
        }
    }, [workspaceId]);

    const initializeWorkspace = useCallback(async () => {
        setLoadingWorkspace(true);
        setWorkspaceError(null);
        try {
            const boot = await fetchApi<BootstrapData>('/api/v1/demo/bootstrap', workspaceId, {
                method: 'POST',
            });
            setBootstrap(boot);
            await loadWorkspaceData();
        } catch (err) {
            setWorkspaceError(err instanceof Error ? err.message : 'Gagal terhubung ke server ArthaSarva.');
        } finally {
            setLoadingWorkspace(false);
        }
    }, [loadWorkspaceData, workspaceId]);

    useEffect(() => {
        void initializeWorkspace();
    }, [initializeWorkspace]);

    // 1.5s visibility-aware short polling while an agent run is QUEUED or RUNNING
    const activeRunId = activeRunDetail?.run.id ?? null;
    const activeRunStatus = activeRunDetail?.run.status ?? null;
    useEffect(() => {
        if (!activeRunId || (activeRunStatus !== 'QUEUED' && activeRunStatus !== 'RUNNING')) {
            return;
        }
        const timer = window.setInterval(async () => {
            if (document.visibilityState !== 'visible') {
                return;
            }
            try {
                const detail = await fetchApi<AgentRunDetail>(
                    `/api/v1/workspaces/${workspaceId}/agent-runs/${activeRunId}`,
                    workspaceId,
                );
                setActiveRunDetail(detail);
                if (detail.run.status !== 'QUEUED' && detail.run.status !== 'RUNNING') {
                    await loadWorkspaceData();
                }
            } catch {
                // Transient poll failure does not terminate polling loop
            }
        }, 1500);

        return () => window.clearInterval(timer);
    }, [activeRunId, activeRunStatus, loadWorkspaceData, workspaceId]);

    const handleUploadFiles = async (files: FileList | null) => {
        if (!files || files.length === 0) {
            return;
        }
        setUploading(true);
        setBanner(null);
        try {
            const file = files[0];
            const form = new FormData();
            form.append('file', file);

            const res = await fetchApi<{
                documentId: string;
                duplicateOfId: string | null;
            }>(`/api/v1/workspaces/${workspaceId}/documents`, workspaceId, {
                method: 'POST',
                headers: {
                    'Idempotency-Key': newIdempotencyKey('upload'),
                },
                body: form,
            });

            await loadWorkspaceData();
            if (res.duplicateOfId) {
                setBanner({
                    kind: 'info',
                    text: `Berkas "${file.name}" terdeteksi duplikat SHA-256 dengan dokumen ${res.duplicateOfId.slice(0, 8)}.`,
                });
            } else {
                setBanner({
                    kind: 'info',
                    text: `Berkas "${file.name}" tersimpan dan siap diperiksa agen.`,
                });
            }
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal mengunggah berkas.',
            });
        } finally {
            setUploading(false);
        }
    };

    const handleStartReconciliation = async () => {
        setStartingRun(true);
        setBanner(null);
        try {
            const headers: Record<string, string> = {
                'Idempotency-Key': newIdempotencyKey('agent-run'),
            };
            const trimmedKey = byokKey.trim();
            if (trimmedKey.length > 0) {
                headers['X-LLM-API-Key'] = trimmedKey;
            }

            const started = await fetchApi<{ runId: string }>(
                `/api/v1/workspaces/${workspaceId}/agent-runs`,
                workspaceId,
                {
                    method: 'POST',
                    headers,
                    body: JSON.stringify({
                        periodCode: '2026-12',
                        goal: agentGoal.trim() || GOAL_PRESETS[0].value,
                    }),
                },
            );
            const detail = await fetchApi<AgentRunDetail>(
                `/api/v1/workspaces/${workspaceId}/agent-runs/${started.runId}`,
                workspaceId,
            );
            setActiveRunDetail(detail);
            await loadWorkspaceData();
            setBanner({
                kind: 'info',
                text: 'Pipeline ReconcilePeriodV1 dijalankan dan setiap tool call direkam ke PostgreSQL.',
            });
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal memulai rekonsiliasi agen.',
            });
        } finally {
            setStartingRun(false);
        }
    };

    const handleResetDemo = async () => {
        setResetting(true);
        setBanner(null);
        try {
            await fetchApi('/api/v1/demo/reset', workspaceId, { method: 'POST' });
            await loadWorkspaceData();
            setBanner({
                kind: 'info',
                text: 'Workspace demo dipulihkan ke dataset awal Toko Kue & Kopi Nusantara.',
            });
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal mengatur ulang demo.',
            });
        } finally {
            setResetting(false);
        }
    };

    const handleDecideProposal = async (
        proposalId: string,
        action: 'APPROVE' | 'EDIT_AND_APPROVE' | 'REJECT',
        payload?: { editedLines?: ProposedLine[]; reason?: string },
    ) => {
        setSubmittingProposalId(proposalId);
        setBanner(null);
        try {
            await fetchApi(`/api/v1/workspaces/${workspaceId}/proposals/${proposalId}/decision`, workspaceId, {
                method: 'POST',
                headers: {
                    'Idempotency-Key': newIdempotencyKey(`decide-${action.toLowerCase()}`),
                },
                body: JSON.stringify({
                    action,
                    editedLines: payload?.editedLines,
                    reason: payload?.reason,
                }),
            });
            await loadWorkspaceData();
            setBanner({
                kind: 'info',
                text:
                    action === 'REJECT'
                        ? 'Proposal ditolak dan dicatat ke Audit Log.'
                        : 'Jurnal tervalidasi dan dibukukan secara append-only ke buku besar.',
            });
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal memproses keputusan proposal.',
            });
        } finally {
            setSubmittingProposalId(null);
        }
    };

    const handleClosePeriod = async (periodId: string) => {
        setClosingPeriod(true);
        setBanner(null);
        try {
            await fetchApi(`/api/v1/workspaces/${workspaceId}/periods/${periodId}/close`, workspaceId, {
                method: 'POST',
                headers: {
                    'Idempotency-Key': newIdempotencyKey('close-period'),
                },
                body: JSON.stringify({ confirmZeroPending: true }),
            });
            await loadWorkspaceData();
            setBanner({
                kind: 'info',
                text: 'Periode 2026-12 resmi dikunci (CLOSED). Laporan SAK EMKM telah final.',
            });
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal menutup periode akuntansi.',
            });
        } finally {
            setClosingPeriod(false);
        }
    };

    const pendingCount = proposals.filter((p) => p.status === 'PENDING_REVIEW').length;
    const activePeriod = periods[0] ?? null;

    return (
        <>
            <Head title="ArthaSarva | Rekonsiliasi Agen & Buku Besar SAK EMKM" />

            <div className="min-h-dvh bg-(--bg) text-(--ink)">
                {/* Compact Sticky Monochrome Pixel Header */}
                <header className="sticky top-0 z-30 border-b-2 border-(--border-ui) bg-(--bg)/95">
                    <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
                        <div className="flex w-full min-w-0 items-center gap-3 sm:w-auto sm:flex-1">
                            <span
                                aria-hidden="true"
                                className="flex h-11 w-11 shrink-0 items-center justify-center border-2 border-(--border-strong) bg-(--slab-bg) font-pixel text-lg font-bold text-(--slab-ink) shadow-[3px_3px_0_var(--shadow-hard)]"
                            >
                                AS
                            </span>
                            <div className="min-w-0 flex-1">
                                <div className="font-display text-base font-bold tracking-tight text-(--ink)">
                                    ArthaSarva
                                </div>
                                <div className="font-mono text-[11px] leading-snug wrap-break-word text-(--muted)">
                                    {bootstrap?.name ?? 'Toko Kue & Kopi Nusantara'} |{' '}
                                    {activePeriod?.periodCode ?? '2026-12'} | {workspaceId.slice(0, 8)}
                                </div>
                            </div>
                        </div>

                        <nav aria-label="Navigasi bab utama" className="hidden items-center gap-2 lg:flex">
                            <button
                                type="button"
                                onClick={() => jumpToSection('dokumen')}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 font-mono text-xs"
                            >
                                01 Dokumen ({documents.length})
                            </button>
                            <button
                                type="button"
                                onClick={() => jumpToSection('persetujuan')}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 font-mono text-xs"
                            >
                                02 Antrean HITL ({pendingCount})
                            </button>
                            <button
                                type="button"
                                onClick={() => jumpToSection('laporan')}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 font-mono text-xs"
                            >
                                03 SAK EMKM ({activePeriod?.status ?? 'OPEN'})
                            </button>
                        </nav>

                        <div className="flex flex-wrap items-center gap-2">
                            <button
                                type="button"
                                onClick={() => setViewMode((m) => (m === 'plain' ? 'accountant' : 'plain'))}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                            >
                                Mode: {viewMode === 'plain' ? 'Pemilik UMKM' : 'Akuntan'}
                            </button>

                            <button
                                type="button"
                                onClick={() => setTheme((t) => (t === 'dark' ? 'light' : 'dark'))}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                            >
                                Tema: {theme === 'dark' ? 'Grafit' : 'Kertas'}
                            </button>

                            <button
                                type="button"
                                disabled={resetting}
                                onClick={handleResetDemo}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                            >
                                <PixelResetIcon className="h-3.5 w-3.5" />
                                {resetting ? 'Mereset...' : 'Reset Demo'}
                            </button>
                        </div>
                    </div>
                </header>

                {/* Above-the-Fold Split Command Workbench */}
                <section className="pixel-grid-bg border-b-2 border-(--border-ui) px-4 py-8 sm:px-6 lg:py-10">
                    <div className="mx-auto grid max-w-7xl grid-cols-1 gap-8 lg:grid-cols-12 lg:items-start">
                        {/* Left Column: Pixel Editorial Title, Custom Goal, Optional BYOK & Primary CTA */}
                        <div className="flex min-w-0 flex-col gap-5 lg:col-span-5">
                            <div className="flex flex-wrap items-center gap-2 font-mono text-xs">
                                <span className="border-2 border-(--border-strong) bg-(--slab-bg) px-2.5 py-1 font-bold text-(--slab-ink)">
                                    HUMAN-IN-THE-LOOP BOOKKEEPING
                                </span>
                                <span className="border border-(--border-ui) bg-(--surface) px-2.5 py-1 text-(--muted)">
                                    {runsCount} EKSEKUSI AGEN
                                </span>
                            </div>

                            <div>
                                <h1 className="pixel-slab text-xl sm:text-2xl">
                                    Rekonsiliasi & Tutup Buku UMKM SAK EMKM
                                </h1>
                                <p className="mt-4 text-sm leading-relaxed text-(--ink)">
                                    Agen OCR mengekstrak bukti belanja ke angka IDR bulat, mendeteksi duplikasi SHA-256
                                    serta transposisi digit, lalu menahan setiap rancangan jurnal di gerbang persetujuan
                                    manusia sebelum masuk ke buku besar append-only.
                                </p>
                            </div>

                            {/* Custom Agent Goal + Presets */}
                            <div className="pixel-panel-strong flex flex-col gap-3 p-4">
                                <label htmlFor="agent-goal-input" className="font-mono text-xs font-bold text-(--ink)">
                                    INSTRUKSI AGEN (DEKOMPOSISI TUGAS)
                                </label>
                                <textarea
                                    id="agent-goal-input"
                                    rows={3}
                                    value={agentGoal}
                                    onChange={(e) => setAgentGoal(e.target.value)}
                                    className="w-full border-2 border-(--border-ui) bg-(--bg) px-3 py-2 text-sm leading-snug text-(--ink)"
                                    placeholder="Tulis instruksi pemeriksaan dokumen untuk periode 2026-12..."
                                />
                                <div className="flex flex-wrap gap-1.5">
                                    {GOAL_PRESETS.map((preset) => (
                                        <button
                                            key={preset.label}
                                            type="button"
                                            onClick={() => setAgentGoal(preset.value)}
                                            className="min-h-[36px] border border-(--border-ui) bg-(--bg) px-2.5 py-1 text-left font-mono text-[11px] font-medium whitespace-normal text-(--ink) hover:border-(--border-strong) hover:bg-(--slab-bg) hover:text-(--slab-ink)"
                                        >
                                            {preset.label}
                                        </button>
                                    ))}
                                </div>

                                {/* Optional BYOK API Key (Session-Only, Never Stored in DB) */}
                                <div className="border-t border-(--border-subtle) pt-3">
                                    <button
                                        type="button"
                                        onClick={() => setShowByokPanel((prev) => !prev)}
                                        className="font-mono text-xs font-bold text-(--muted) underline underline-offset-4 hover:text-(--ink)"
                                    >
                                        {showByokPanel
                                            ? 'Tutup Kunci API Opsional (BYOK)'
                                            : 'Atur Kunci API Sendiri (Opsional / BYOK)'}
                                    </button>
                                    {showByokPanel && (
                                        <div className="mt-2.5 flex flex-col gap-2">
                                            <label
                                                htmlFor="byok-key-input"
                                                className="font-mono text-[11px] text-(--muted)"
                                            >
                                                Header X-LLM-API-Key (tersimpan hanya di sessionStorage browser, tidak
                                                disimpan ke database). Kosongkan untuk memakai cache SHA-256 & fallback
                                                server.
                                            </label>
                                            <input
                                                id="byok-key-input"
                                                type="password"
                                                autoComplete="off"
                                                value={byokKey}
                                                onChange={(e) => {
                                                    setByokKey(e.target.value);
                                                    saveSessionLlmKey(e.target.value);
                                                }}
                                                placeholder="AIza... atau sk-..."
                                                className="min-h-[40px] w-full border-2 border-(--border-ui) bg-(--bg) px-3 py-1.5 font-mono text-xs text-(--ink)"
                                            />
                                        </div>
                                    )}
                                </div>

                                <div className="flex flex-wrap items-center gap-3 pt-1">
                                    <button
                                        type="button"
                                        disabled={startingRun || loadingWorkspace}
                                        onClick={handleStartReconciliation}
                                        className="pixel-btn pixel-btn-primary w-full sm:w-auto"
                                    >
                                        <PixelPlayIcon className="h-4 w-4" />
                                        {startingRun ? 'Memulai Pipeline Agen...' : 'Jalankan Rekonsiliasi Agen'}
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => jumpToSection('persetujuan')}
                                        className="pixel-btn pixel-btn-secondary w-full sm:w-auto"
                                    >
                                        Lihat Antrean HITL ({pendingCount})
                                    </button>
                                </div>
                            </div>
                        </div>

                        {/* Right Column: Always-Visible Durable Workflow Pipeline Rail */}
                        <div className="min-w-0 lg:col-span-7">
                            <AgentPipelineRail
                                runDetail={activeRunDetail}
                                pendingCount={pendingCount}
                                onJumpToApprovals={() => jumpToSection('persetujuan')}
                            />
                        </div>
                    </div>
                </section>

                <main className="mx-auto flex max-w-7xl flex-col gap-10 px-4 py-8 sm:px-6">
                    {/* Feedback / Error Banner */}
                    {(banner || workspaceError) && (
                        <div
                            role={banner?.kind === 'error' || workspaceError ? 'alert' : 'status'}
                            className="pixel-panel-strong flex flex-wrap items-center justify-between gap-3 px-4 py-3"
                        >
                            <div className="flex items-center gap-2 font-mono text-xs font-semibold text-(--ink)">
                                <PixelAlertIcon className="h-4 w-4 shrink-0" />
                                <span>{workspaceError ?? banner?.text}</span>
                            </div>
                            {workspaceError && (
                                <button
                                    type="button"
                                    onClick={initializeWorkspace}
                                    className="pixel-btn pixel-btn-primary px-3 py-1 text-xs"
                                >
                                    Muat Ulang
                                </button>
                            )}
                        </div>
                    )}

                    {/* Chapter 01: Documents & Bank Statements */}
                    <section id="dokumen" className="scroll-mt-24">
                        <div className="pixel-checker mb-6" aria-hidden="true" />
                        <div className="mb-5 flex flex-wrap items-center gap-4">
                            <span className="pixel-chapter-num" aria-hidden="true">
                                01
                            </span>
                            <div>
                                <div className="font-mono text-xs font-bold text-(--muted)">
                                    BAB 01 / INPUT BUKTI TRANSAKSI
                                </div>
                                <h2 className="font-display text-xl font-bold text-(--ink)">
                                    Kotak Masuk Dokumen & Mutasi Bank
                                </h2>
                            </div>
                        </div>

                        <DocumentInbox
                            workspaceId={workspaceId}
                            documents={documents}
                            loading={loadingWorkspace}
                            error={workspaceError}
                            uploading={uploading}
                            onRetry={initializeWorkspace}
                            onUploadFiles={handleUploadFiles}
                        />
                    </section>

                    {/* Chapter 02: Split-Screen HITL Approval Queue */}
                    <section id="persetujuan" className="scroll-mt-24">
                        <div className="pixel-checker mb-6" aria-hidden="true" />
                        <div className="mb-5 flex flex-wrap items-center gap-4">
                            <span className="pixel-chapter-num" aria-hidden="true">
                                02
                            </span>
                            <div>
                                <div className="font-mono text-xs font-bold text-(--muted)">
                                    BAB 02 / GERBANG HUMAN-IN-THE-LOOP (GATE 1)
                                </div>
                                <h2 className="font-display text-xl font-bold text-(--ink)">
                                    Antrean Persetujuan Usulan Jurnal
                                </h2>
                            </div>
                        </div>

                        <ProposalQueue
                            workspaceId={workspaceId}
                            proposals={proposals}
                            auditLogs={auditLogs}
                            accounts={sakReport?.accounts ?? []}
                            viewMode={viewMode}
                            loading={loadingWorkspace}
                            error={workspaceError}
                            submittingId={submittingProposalId}
                            onRetry={initializeWorkspace}
                            onDecide={handleDecideProposal}
                        />
                    </section>

                    {/* Chapter 03: Period Close & 3-Component SAK EMKM */}
                    <section id="laporan" className="scroll-mt-24">
                        <div className="pixel-checker mb-6" aria-hidden="true" />
                        <div className="mb-5 flex flex-wrap items-center gap-4">
                            <span className="pixel-chapter-num" aria-hidden="true">
                                03
                            </span>
                            <div>
                                <div className="font-mono text-xs font-bold text-(--muted)">
                                    BAB 03 / PENYAJIAN STANDAR IAI (GATE 2)
                                </div>
                                <h2 className="font-display text-xl font-bold text-(--ink)">
                                    Tutup Buku & Laporan Keuangan SAK EMKM
                                </h2>
                            </div>
                        </div>

                        <SakEmkmReports
                            period={activePeriod}
                            report={sakReport}
                            loading={loadingWorkspace}
                            error={workspaceError}
                            closing={closingPeriod}
                            onRetry={initializeWorkspace}
                            onClosePeriod={handleClosePeriod}
                        />
                    </section>
                </main>

                <footer className="mt-10 border-t-2 border-(--border-ui) bg-(--surface) px-4 py-5 sm:px-6">
                    <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 font-mono text-xs text-(--muted)">
                        <span>ArthaSarva | Data Sintetis UMKM & Standar SAK EMKM IAI</span>
                        <span>Laravel Rust v{laravelVersion} + PostgreSQL</span>
                    </div>
                </footer>
            </div>
        </>
    );
}

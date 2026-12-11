import { Head } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { PixelAlertIcon, PixelCheckIcon, PixelDocIcon, PixelPlayIcon, PixelResetIcon } from '../components/PixelIcons';
import { ProposalQueue } from '../components/ProposalQueue';
import { SakEmkmReports } from '../components/SakEmkmReports';
import {
    fetchApi,
    fetchDocumentBlobUrl,
    getOrCreateWorkspaceId,
    getSavedTheme,
    newIdempotencyKey,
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

type ActiveTab = 'documents' | 'agent' | 'approvals' | 'reports';

interface WelcomeProps {
    laravelVersion: string;
}

function DocumentThumbnail({
    workspaceId,
    fileUrl,
    docType,
    filename,
}: {
    workspaceId: string;
    fileUrl: string;
    docType: DocumentSummary['docType'];
    filename: string;
}) {
    const [src, setSrc] = useState<string | null>(null);

    useEffect(() => {
        if (docType !== 'RECEIPT_IMAGE' && docType !== 'WA_TRANSFER') {
            setSrc(null);
            return;
        }
        let active = true;
        let objUrl: string | null = null;
        fetchDocumentBlobUrl(fileUrl, workspaceId)
            .then((url) => {
                if (!active) {
                    URL.revokeObjectURL(url);
                    return;
                }
                objUrl = url;
                setSrc(url);
            })
            .catch(() => {
                if (active) {
                    setSrc(null);
                }
            });

        return () => {
            active = false;
            if (objUrl) {
                URL.revokeObjectURL(objUrl);
            }
        };
    }, [docType, fileUrl, workspaceId]);

    if (docType === 'BANK_CSV' || docType === 'BANK_XLSX') {
        return (
            <div className="flex h-20 w-20 shrink-0 flex-col items-center justify-center border-2 border-(--border-ui) bg-(--bg) font-mono text-xs font-bold text-(--ink)">
                <span>CSV</span>
                <span className="text-[10px] text-(--muted)">BANK</span>
            </div>
        );
    }

    if (!src) {
        return (
            <div className="flex h-20 w-20 shrink-0 items-center justify-center border-2 border-(--border-ui) bg-(--bg) font-mono text-[10px] text-(--muted)">
                IMG
            </div>
        );
    }

    return (
        <img
            src={src}
            alt={filename}
            className="pixel-img h-20 w-20 shrink-0 border-2 border-(--border-ui) bg-(--bg) object-cover"
        />
    );
}

export default function Welcome({ laravelVersion }: WelcomeProps) {
    const [workspaceId] = useState<string>(() => getOrCreateWorkspaceId());
    const [theme, setTheme] = useState<ThemeMode>(() => getSavedTheme());
    const [viewMode, setViewMode] = useState<ViewMode>('plain');
    const [activeTab, setActiveTab] = useState<ActiveTab>('documents');

    const [bootstrap, setBootstrap] = useState<BootstrapData | null>(null);
    const [documents, setDocuments] = useState<DocumentSummary[]>([]);
    const [runs, setRuns] = useState<AgentRunRecord[]>([]);
    const [activeRunDetail, setActiveRunDetail] = useState<AgentRunDetail | null>(null);
    const [proposals, setProposals] = useState<ProposalItem[]>([]);
    const [auditLogs, setAuditLogs] = useState<AuditLogItem[]>([]);
    const [periods, setPeriods] = useState<PeriodSummary[]>([]);
    const [sakReport, setSakReport] = useState<SakEmkmData | null>(null);

    const [loadingWorkspace, setLoadingWorkspace] = useState(true);
    const [workspaceError, setWorkspaceError] = useState<string | null>(null);
    const [banner, setBanner] = useState<{ kind: 'info' | 'error'; text: string } | null>(null);

    const [uploading, setUploading] = useState(false);
    const [startingRun, setStartingRun] = useState(false);
    const [resetting, setResetting] = useState(false);
    const [submittingProposalId, setSubmittingProposalId] = useState<string | null>(null);
    const [closingPeriod, setClosingPeriod] = useState(false);

    const fileInputRef = useRef<HTMLInputElement | null>(null);

    useEffect(() => {
        saveTheme(theme);
    }, [theme]);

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
        setRuns(runList);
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

    // 1.2s short polling while an agent run is QUEUED or RUNNING
    const activeRunId = activeRunDetail?.run.id ?? null;
    const activeRunStatus = activeRunDetail?.run.status ?? null;
    useEffect(() => {
        if (!activeRunId || (activeRunStatus !== 'QUEUED' && activeRunStatus !== 'RUNNING')) {
            return;
        }
        const timer = window.setInterval(async () => {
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
        }, 1200);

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
            if (fileInputRef.current) {
                fileInputRef.current.value = '';
            }
        }
    };

    const handleStartReconciliation = async () => {
        setStartingRun(true);
        setBanner(null);
        try {
            const started = await fetchApi<{ runId: string }>(
                `/api/v1/workspaces/${workspaceId}/agent-runs`,
                workspaceId,
                {
                    method: 'POST',
                    headers: {
                        'Idempotency-Key': newIdempotencyKey('agent-run'),
                    },
                    body: JSON.stringify({ periodCode: '2026-12' }),
                },
            );
            setActiveTab('agent');
            const detail = await fetchApi<AgentRunDetail>(
                `/api/v1/workspaces/${workspaceId}/agent-runs/${started.runId}`,
                workspaceId,
            );
            setActiveRunDetail(detail);
            await loadWorkspaceData();
            setBanner({
                kind: 'info',
                text: 'Workflow ReconcilePeriodV1 berjalan dan mencatat setiap langkah ke PostgreSQL.',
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
            setActiveTab('documents');
            setBanner({
                kind: 'info',
                text: 'Workspace demo berhasil dipulihkan ke dataset awal Toko Kue & Kopi Nusantara.',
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
                        <div className="flex items-center gap-3">
                            <span
                                aria-hidden="true"
                                className="flex h-10 w-10 items-center justify-center border-2 border-(--border-strong) bg-(--slab-bg) font-pixel text-lg font-bold text-(--slab-ink) shadow-[3px_3px_0_var(--shadow-hard)]"
                            >
                                AS
                            </span>
                            <div>
                                <div className="font-display text-base font-bold tracking-tight text-(--ink)">
                                    ArthaSarva
                                </div>
                                <div className="font-mono text-[11px] text-(--muted)">
                                    SESI: {workspaceId.slice(0, 8)}
                                </div>
                            </div>
                        </div>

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

                <main className="mx-auto flex max-w-7xl flex-col gap-6 px-4 py-6 sm:px-6">
                    {/* Hero Command Band */}
                    <section className="grid grid-cols-1 gap-6 lg:grid-cols-12">
                        <div className="flex flex-col justify-between gap-4 lg:col-span-7">
                            <div className="flex flex-col items-start gap-3">
                                <span className="font-mono text-xs font-semibold text-(--muted)">
                                    WORKBENCH REKONSILIASI SAK EMKM
                                </span>
                                <h1 className="font-display text-2xl leading-tight font-bold tracking-tight text-(--ink) sm:text-4xl">
                                    Rekonsiliasi Nota & Mutasi Bank,{' '}
                                    <span className="pixel-slab font-pixel text-2xl sm:text-4xl">
                                        Terkendali Manusia
                                    </span>
                                </h1>
                                <p className="max-w-2xl text-sm leading-relaxed text-(--muted) sm:text-base">
                                    Agen memindai nota, menormalkan CSV bank, dan melacak anomali tukar digit. Buku
                                    besar tetap append-only hingga Anda menekan Setujui.
                                </p>
                            </div>

                            <div className="flex flex-wrap items-center gap-3">
                                <button
                                    type="button"
                                    disabled={startingRun || loadingWorkspace}
                                    onClick={handleStartReconciliation}
                                    className="pixel-btn pixel-btn-primary"
                                >
                                    <PixelPlayIcon className="h-4 w-4" />
                                    {startingRun ? 'Menjadwalkan Agen...' : 'Jalankan Rekonsiliasi Agen'}
                                </button>

                                <button
                                    type="button"
                                    onClick={() => setActiveTab('approvals')}
                                    className="pixel-btn pixel-btn-secondary"
                                >
                                    Antrean Persetujuan ({pendingCount})
                                </button>
                            </div>
                        </div>

                        {/* Live Real-DB Status Matrix */}
                        <div className="pixel-panel-strong flex flex-col justify-between gap-4 p-5 lg:col-span-5">
                            <div className="flex items-center justify-between border-b-2 border-(--border-subtle) pb-2">
                                <span className="font-mono text-xs font-bold text-(--ink)">
                                    STATUS WORKSPACE TERISOLASI
                                </span>
                                <span className="border border-(--border-ui) px-2 py-0.5 font-mono text-[11px] text-(--ink)">
                                    {activePeriod?.status ?? 'MEMUAT'}
                                </span>
                            </div>

                            <div className="text-sm font-semibold text-(--ink)">
                                {bootstrap?.name ?? 'Toko Kue & Kopi Nusantara (Data Sintetis)'}
                            </div>

                            <dl className="grid grid-cols-2 gap-3">
                                <div className="border border-(--border-ui) bg-(--bg) p-3">
                                    <dt className="font-mono text-[11px] text-(--muted)">DOKUMEN MASUK</dt>
                                    <dd className="tabular-idr mt-1 text-xl font-bold text-(--ink)">
                                        {documents.length}
                                    </dd>
                                </div>
                                <div className="border border-(--border-ui) bg-(--bg) p-3">
                                    <dt className="font-mono text-[11px] text-(--muted)">ANTRIAN HITL</dt>
                                    <dd className="tabular-idr mt-1 text-xl font-bold text-(--ink)">{pendingCount}</dd>
                                </div>
                                <div className="border border-(--border-ui) bg-(--bg) p-3">
                                    <dt className="font-mono text-[11px] text-(--muted)">JURNAL TERBUKU</dt>
                                    <dd className="tabular-idr mt-1 text-xl font-bold text-(--ink)">
                                        {sakReport?.journalEntries.length ?? 0}
                                    </dd>
                                </div>
                                <div className="border border-(--border-ui) bg-(--bg) p-3">
                                    <dt className="font-mono text-[11px] text-(--muted)">RIWAYAT RUN</dt>
                                    <dd className="tabular-idr mt-1 text-xl font-bold text-(--ink)">{runs.length}</dd>
                                </div>
                            </dl>
                        </div>
                    </section>

                    <div className="pixel-checker" aria-hidden="true" />

                    {/* Global Feedback Banner */}
                    {banner && (
                        <div
                            role="status"
                            className={`flex flex-wrap items-center justify-between gap-3 border-2 p-3.5 font-mono text-xs ${
                                banner.kind === 'error'
                                    ? 'border-(--border-strong) bg-(--slab-bg) text-(--slab-ink)'
                                    : 'border-(--border-strong) bg-(--surface-alt) text-(--ink)'
                            }`}
                        >
                            <span>{banner.text}</span>
                            <button
                                type="button"
                                onClick={() => setBanner(null)}
                                className="underline underline-offset-4"
                            >
                                Tutup
                            </button>
                        </div>
                    )}

                    {/* 4-Tab Keyboard-Navigable Bar */}
                    <nav aria-label="Tahapan Kerja ArthaSarva" className="flex flex-wrap gap-2">
                        {(
                            [
                                { id: 'documents', label: `01 Dokumen (${documents.length})` },
                                { id: 'agent', label: `02 Jejak Agen (${activeRunDetail?.steps.length ?? 0})` },
                                { id: 'approvals', label: `03 Persetujuan HITL (${pendingCount})` },
                                { id: 'reports', label: '04 Tutup Buku & SAK EMKM' },
                            ] as const
                        ).map((tab) => {
                            const active = activeTab === tab.id;
                            return (
                                <button
                                    key={tab.id}
                                    type="button"
                                    onClick={() => setActiveTab(tab.id)}
                                    className={`pixel-btn ${
                                        active ? 'pixel-btn-primary' : 'pixel-btn-secondary'
                                    } text-xs`}
                                >
                                    {tab.label}
                                </button>
                            );
                        })}
                    </nav>

                    {/* Tab 01: Documents & Upload */}
                    {activeTab === 'documents' && (
                        <section className="flex flex-col gap-5">
                            <div className="pixel-panel-strong flex flex-col gap-4 p-5">
                                <div className="flex flex-wrap items-center justify-between gap-3">
                                    <div>
                                        <h2 className="font-display text-lg font-bold text-(--ink)">
                                            Unggah Nota Belanja & Mutasi Bank
                                        </h2>
                                        <p className="mt-1 text-sm text-(--muted)">
                                            Terima foto nota (JPG/PNG maks 10 MB) dan CSV bank berantakan (maks 5 MB).
                                            File identik otomatis ditandai via SHA-256.
                                        </p>
                                    </div>

                                    <div className="flex flex-wrap gap-2">
                                        <input
                                            ref={fileInputRef}
                                            type="file"
                                            accept=".png,.jpg,.jpeg,.csv,.xlsx"
                                            aria-label="Pilih berkas nota atau mutasi bank"
                                            onChange={(e) => handleUploadFiles(e.target.files)}
                                            className="sr-only"
                                        />
                                        <button
                                            type="button"
                                            disabled={uploading}
                                            onClick={() => fileInputRef.current?.click()}
                                            className="pixel-btn pixel-btn-primary"
                                        >
                                            <PixelDocIcon className="h-4 w-4" />
                                            {uploading ? 'Mengunggah...' : 'Pilih Berkas untuk Diunggah'}
                                        </button>
                                    </div>
                                </div>
                            </div>

                            {loadingWorkspace ? (
                                <div className="pixel-panel p-6 font-mono text-sm text-(--muted)">
                                    Menyiapkan dokumen workspace...
                                </div>
                            ) : workspaceError ? (
                                <div className="pixel-panel-strong flex flex-col gap-3 p-6">
                                    <p className="font-mono text-sm font-bold text-(--ink)">
                                        Koneksi Workspace Bermasalah
                                    </p>
                                    <p className="text-sm text-(--muted)">{workspaceError}</p>
                                    <div>
                                        <button
                                            type="button"
                                            onClick={initializeWorkspace}
                                            className="pixel-btn pixel-btn-primary"
                                        >
                                            Coba Lagi
                                        </button>
                                    </div>
                                </div>
                            ) : documents.length === 0 ? (
                                <div className="pixel-panel p-6">
                                    <p className="text-sm text-(--muted)">
                                        Belum ada dokumen di workspace ini. Unggah foto nota atau klik Reset Demo.
                                    </p>
                                </div>
                            ) : (
                                <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                                    {documents.map((doc) => (
                                        <article key={doc.id} className="pixel-panel flex items-start gap-4 p-4">
                                            <DocumentThumbnail
                                                workspaceId={workspaceId}
                                                fileUrl={doc.fileUrl}
                                                docType={doc.docType}
                                                filename={doc.filename}
                                            />
                                            <div className="flex min-w-0 flex-1 flex-col gap-1.5">
                                                <div className="flex flex-wrap items-center justify-between gap-2">
                                                    <span className="border border-(--border-ui) bg-(--bg) px-2 py-0.5 font-mono text-[11px] font-semibold text-(--ink)">
                                                        {doc.docType}
                                                    </span>
                                                    <span className="font-mono text-xs font-bold text-(--ink)">
                                                        {doc.status}
                                                    </span>
                                                </div>
                                                <h3 className="truncate font-display text-sm font-bold text-(--ink)">
                                                    {doc.filename}
                                                </h3>
                                                <p className="truncate font-mono text-[11px] text-(--muted)">
                                                    SHA-256: {doc.sha256Hash.slice(0, 18)}...
                                                </p>
                                            </div>
                                        </article>
                                    ))}
                                </div>
                            )}
                        </section>
                    )}

                    {/* Tab 02: Live Agent Activity Rail (Short Polling) */}
                    {activeTab === 'agent' && (
                        <section className="flex flex-col gap-5">
                            <div className="pixel-panel-strong flex flex-wrap items-center justify-between gap-4 p-5">
                                <div>
                                    <div className="font-mono text-xs font-bold text-(--muted)">
                                        DURABLE WORKFLOW: RECONCILE_PERIOD_V1 (POLLING 1.2S)
                                    </div>
                                    <h2 className="mt-1 font-display text-lg font-bold text-(--ink)">
                                        {activeRunDetail?.run.goal ?? 'Belum Ada Eksekusi Agen'}
                                    </h2>
                                </div>

                                <div className="flex flex-wrap items-center gap-3">
                                    {activeRunDetail && (
                                        <span className="border-2 border-(--border-strong) bg-(--slab-bg) px-3 py-1 font-mono text-xs font-bold text-(--slab-ink)">
                                            STATUS: {activeRunDetail.run.status}
                                        </span>
                                    )}
                                    {activeRunDetail?.run.status === 'AWAITING_HUMAN' && (
                                        <button
                                            type="button"
                                            onClick={() => setActiveTab('approvals')}
                                            className="pixel-btn pixel-btn-primary text-xs"
                                        >
                                            Lanjut ke Persetujuan HITL ({pendingCount})
                                        </button>
                                    )}
                                </div>
                            </div>

                            {!activeRunDetail ? (
                                <div className="pixel-panel p-6">
                                    <p className="text-sm text-(--muted)">
                                        Klik tombol <strong className="text-(--ink)">Jalankan Rekonsiliasi Agen</strong>{' '}
                                        di bagian atas untuk melihat pemanggilan alat OCR, parser CSV, deteksi duplikat,
                                        dan pelacakan selisih angka secara berurutan.
                                    </p>
                                </div>
                            ) : (
                                <div className="flex flex-col gap-3">
                                    {activeRunDetail.steps.map((step) => (
                                        <div key={step.id} className="pixel-panel flex flex-col gap-2 p-4">
                                            <div className="flex flex-wrap items-center justify-between gap-2">
                                                <div className="flex items-center gap-2">
                                                    <span className="flex h-7 w-7 items-center justify-center border border-(--border-strong) bg-(--slab-bg) font-mono text-xs font-bold text-(--slab-ink)">
                                                        {String(step.stepIndex).padStart(2, '0')}
                                                    </span>
                                                    <span className="font-mono text-sm font-bold text-(--ink)">
                                                        {step.toolName}
                                                    </span>
                                                </div>
                                                <div className="flex items-center gap-2 font-mono text-xs">
                                                    <span className="text-(--muted)">{step.latencyMs} ms</span>
                                                    <span className="inline-flex items-center gap-1 border border-(--border-strong) px-2 py-0.5 font-bold text-(--ink)">
                                                        {step.status === 'OK' ? (
                                                            <PixelCheckIcon className="h-3 w-3" />
                                                        ) : (
                                                            <PixelAlertIcon className="h-3 w-3" />
                                                        )}
                                                        {step.status}
                                                    </span>
                                                </div>
                                            </div>
                                            <pre className="overflow-x-auto border border-(--border-subtle) bg-(--bg) p-2.5 font-mono text-xs text-(--muted)">
                                                {JSON.stringify(step.outputSummary)}
                                            </pre>
                                        </div>
                                    ))}
                                </div>
                            )}
                        </section>
                    )}

                    {/* Tab 03: Split-Screen HITL Approval Queue */}
                    {activeTab === 'approvals' && (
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
                    )}

                    {/* Tab 04: Period Close & 3-Component SAK EMKM */}
                    {activeTab === 'reports' && (
                        <SakEmkmReports
                            period={activePeriod}
                            report={sakReport}
                            loading={loadingWorkspace}
                            error={workspaceError}
                            closing={closingPeriod}
                            onRetry={initializeWorkspace}
                            onClosePeriod={handleClosePeriod}
                        />
                    )}
                </main>

                <footer className="mt-10 border-t-2 border-(--border-ui) bg-(--surface) px-4 py-4 sm:px-6">
                    <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 font-mono text-xs text-(--muted)">
                        <span>ArthaSarva | Data Sintetis UMKM & Standar SAK EMKM IAI</span>
                        <span>Laravel Rust v{laravelVersion} + PostgreSQL 16</span>
                    </div>
                </footer>
            </div>
        </>
    );
}

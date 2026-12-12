import { Head } from '@inertiajs/react';
import { useCallback, useEffect, useState } from 'react';

import { AgentTechnicalModal, ReconcileProgressStrip } from '../components/AgentPipelineRail';
import { ConnectorsPanel } from '../components/ConnectorsPanel';
import { DocumentInbox } from '../components/DocumentInbox';
import { NotificationGateBanner } from '../components/NotificationGateBanner';
import { PixelAlertIcon, PixelBellIcon, PixelPlayIcon, PixelResetIcon } from '../components/PixelIcons';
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
    ConnectorMode,
    ConnectorSystemType,
    DocumentSummary,
    FinanceTaxOverviewData,
    PeriodSummary,
    ProposalItem,
    ProposedLine,
    SakEmkmData,
    SettlementVerificationResult,
    ThemeMode,
} from '../types/arthasarva';

type WorkflowStep = 1 | 2 | 3;

interface WelcomeProps {
    laravelVersion: string;
}

const DEFAULT_GOAL =
    'Periksa seluruh foto nota dan mutasi rekening 2026-12, deteksi nota ganda atau selisih angka, dan siapkan draft jurnal.';

export default function Welcome({ laravelVersion }: WelcomeProps) {
    const [workspaceId] = useState<string>(() => getOrCreateWorkspaceId());
    const [theme, setTheme] = useState<ThemeMode>(() => getSavedTheme());
    const [activeStep, setActiveStep] = useState<WorkflowStep>(1);

    const [bootstrap, setBootstrap] = useState<BootstrapData | null>(null);
    const [documents, setDocuments] = useState<DocumentSummary[]>([]);
    const [activeRunDetail, setActiveRunDetail] = useState<AgentRunDetail | null>(null);
    const [proposals, setProposals] = useState<ProposalItem[]>([]);
    const [auditLogs, setAuditLogs] = useState<AuditLogItem[]>([]);
    const [periods, setPeriods] = useState<PeriodSummary[]>([]);
    const [sakReport, setSakReport] = useState<SakEmkmData | null>(null);
    const [financeOverview, setFinanceOverview] = useState<FinanceTaxOverviewData | null>(null);
    const [settlementRunId, setSettlementRunId] = useState<string | null>(null);

    const [agentGoal, setAgentGoal] = useState<string>(DEFAULT_GOAL);
    const [showAdvancedAi, setShowAdvancedAi] = useState<boolean>(false);
    const [showTechnicalModal, setShowTechnicalModal] = useState<boolean>(false);
    const [byokKey, setByokKey] = useState<string>(() => getSessionLlmKey());

    const [loadingWorkspace, setLoadingWorkspace] = useState(true);
    const [workspaceError, setWorkspaceError] = useState<string | null>(null);
    const [banner, setBanner] = useState<{ kind: 'info' | 'error'; text: string } | null>(null);

    const [uploading, setUploading] = useState(false);
    const [startingRun, setStartingRun] = useState(false);
    const [resetting, setResetting] = useState(false);
    const [submittingProposalId, setSubmittingProposalId] = useState<string | null>(null);
    const [verifyingNotificationId, setVerifyingNotificationId] = useState<string | null>(null);
    const [closingPeriod, setClosingPeriod] = useState(false);

    useEffect(() => {
        saveTheme(theme);
    }, [theme]);

    const loadWorkspaceData = useCallback(async () => {
        const [docs, runList, propList, logs, periodList, report, financeTax] = await Promise.all([
            fetchApi<DocumentSummary[]>(`/api/v1/workspaces/${workspaceId}/documents`, workspaceId),
            fetchApi<AgentRunRecord[]>(`/api/v1/workspaces/${workspaceId}/agent-runs`, workspaceId),
            fetchApi<ProposalItem[]>(`/api/v1/workspaces/${workspaceId}/proposals?pageSize=50`, workspaceId),
            fetchApi<AuditLogItem[]>(`/api/v1/workspaces/${workspaceId}/audit-logs`, workspaceId),
            fetchApi<PeriodSummary[]>(`/api/v1/workspaces/${workspaceId}/periods`, workspaceId),
            fetchApi<SakEmkmData>(`/api/v1/workspaces/${workspaceId}/reports/sak-emkm?periodCode=2026-12`, workspaceId),
            fetchApi<FinanceTaxOverviewData>(`/api/v1/workspaces/${workspaceId}/finance-tax/overview`, workspaceId),
        ]);

        setDocuments(docs);
        setProposals(propList);
        setAuditLogs(logs);
        setPeriods(periodList);
        setSakReport(report);
        setFinanceOverview(financeTax);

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
        if (typeof window !== 'undefined') {
            const params = new URLSearchParams(window.location.search);
            const verifiedBatch = params.get('verified_batch');
            if (verifiedBatch) {
                setActiveStep(3);
                setBanner({
                    kind: 'info',
                    text: `Verifikasi 1-klik berhasil! Batch ${verifiedBatch} telah dieksekusi permanen & dibukukan.`,
                });
            }
        }
    }, [initializeWorkspace]);

    // 1.5s visibility-aware polling while AI workflows are running
    const activeRunId = settlementRunId ?? activeRunDetail?.run.id ?? null;
    const activeRunStatus = activeRunDetail?.run.status ?? null;
    useEffect(() => {
        if (!activeRunId || (!settlementRunId && activeRunStatus !== 'QUEUED' && activeRunStatus !== 'RUNNING')) {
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
                    setSettlementRunId(null);
                    await loadWorkspaceData();
                    if (detail.run.status === 'AWAITING_HUMAN') {
                        setActiveStep(2);
                        setBanner({
                            kind: 'info',
                            text: 'Agen AI berhenti di Gerbang Persetujuan! Notifikasi 1-klik & draft jurnal siap ditinjau di Langkah 2.',
                        });
                    }
                }
            } catch {
                // Transient poll failure does not terminate polling loop
            }
        }, 1500);

        return () => window.clearInterval(timer);
    }, [activeRunId, activeRunStatus, loadWorkspaceData, settlementRunId, workspaceId]);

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
                    text: `Berkas "${file.name}" sama persis dengan dokumen sebelumnya, ditolak otomatis agar tidak ganda.`,
                });
            } else {
                setBanner({
                    kind: 'info',
                    text: `Berkas "${file.name}" berhasil ditambahkan. Klik "Jalankan Rekonsiliasi AI" untuk mencocokkannya.`,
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

    const handleUpdateConnector = async (
        systemType: ConnectorSystemType,
        mode: ConnectorMode,
        endpointUrl?: string,
    ) => {
        try {
            await fetchApi(`/api/v1/workspaces/${workspaceId}/connectors/${systemType}`, workspaceId, {
                method: 'PUT',
                body: JSON.stringify({
                    mode,
                    endpointUrl: endpointUrl?.trim() ? endpointUrl.trim() : null,
                }),
            });
            await loadWorkspaceData();
            setBanner({
                kind: 'info',
                text: `Konfigurasi konektor ${systemType === 'FINANCE_ERP' ? 'Keuangan Perusahaan' : 'Portal Pajak DJP'} diperbarui.`,
            });
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal memperbarui konektor.',
            });
            throw err;
        }
    };

    const handleVerifyNotification = async (
        notificationId: string,
        action: 'VERIFY_AND_EXECUTE' | 'REJECT',
        metadata?: { approverLabel?: string; decisionNote?: string },
    ) => {
        setVerifyingNotificationId(notificationId);
        setBanner(null);
        try {
            const res = await fetchApi<SettlementVerificationResult>(
                `/api/v1/workspaces/${workspaceId}/notifications/${notificationId}/verify`,
                workspaceId,
                {
                    method: 'POST',
                    headers: {
                        'Idempotency-Key': newIdempotencyKey(`verify-${action.toLowerCase()}`),
                    },
                    body: JSON.stringify({
                        action,
                        approverLabel: metadata?.approverLabel?.trim() || null,
                        decisionNote: metadata?.decisionNote?.trim() || null,
                    }),
                },
            );
            await loadWorkspaceData();
            if (action === 'VERIFY_AND_EXECUTE') {
                setBanner({
                    kind: 'info',
                    text: `Eksekusi permanen selesai! Batch ${res.batchCode} tercatat (${res.externalBankRef ?? 'OK'}) & siap diaudit di Langkah 3.`,
                });
            } else {
                setBanner({
                    kind: 'info',
                    text: `Batch ${res.batchCode} ditolak di gerbang HITL. Tidak ada dana keluar atau jurnal berubah.`,
                });
            }
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal memverifikasi notifikasi 1-klik.',
            });
        } finally {
            setVerifyingNotificationId(null);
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

            const [settlementStarted, reconcileStarted] = await Promise.all([
                fetchApi<{ agentRunId?: string | null }>(
                    `/api/v1/workspaces/${workspaceId}/settlement-runs`,
                    workspaceId,
                    {
                        method: 'POST',
                        headers: { 'Idempotency-Key': newIdempotencyKey('settlement-run') },
                        body: JSON.stringify({
                            periodCode: '2026-12',
                        }),
                    },
                ),
                fetchApi<{ runId: string }>(`/api/v1/workspaces/${workspaceId}/agent-runs`, workspaceId, {
                    method: 'POST',
                    headers,
                    body: JSON.stringify({
                        periodCode: '2026-12',
                        goal: agentGoal.trim() || DEFAULT_GOAL,
                    }),
                }),
            ]);

            const trackedRunId = settlementStarted.agentRunId ?? reconcileStarted.runId;
            if (settlementStarted.agentRunId) {
                setSettlementRunId(settlementStarted.agentRunId);
            }
            const detail = await fetchApi<AgentRunDetail>(
                `/api/v1/workspaces/${workspaceId}/agent-runs/${trackedRunId}`,
                workspaceId,
            );
            setActiveRunDetail(detail);
            await loadWorkspaceData();
            if (detail.run.status === 'AWAITING_HUMAN') {
                setActiveStep(2);
                setBanner({
                    kind: 'info',
                    text: 'Agen AI selesai menarik kewajiban ERP & Pajak, mencocokkan saldo kas, dan berhenti di Gerbang 1-Klik.',
                });
            } else {
                setBanner({
                    kind: 'info',
                    text: 'Agen AI sedang menarik kewajiban ERP & Pajak, mencocokkan saldo kas, serta memeriksa dokumen...',
                });
            }
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal memulai eksekusi agen otonom.',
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
            setActiveStep(1);
            setBanner({
                kind: 'info',
                text: 'Data latihan berhasil dipulihkan ke kondisi awal. Klik "Jalankan Rekonsiliasi AI" pada Langkah 1.',
            });
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal mengatur ulang data demo.',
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
                        ? 'Draft jurnal ditolak dan dicatat ke riwayat audit.'
                        : 'Draft jurnal disetujui dan langsung dibukukan ke Buku Besar.',
            });
        } catch (err) {
            setBanner({
                kind: 'error',
                text: err instanceof Error ? err.message : 'Gagal memproses keputusan draft jurnal.',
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
                text: 'Periode 2026-12 resmi ditutup (CLOSED). Laporan Laba Rugi dan Neraca telah final.',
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

    const pendingProposalsCount = proposals.filter((p) => p.status === 'PENDING_REVIEW').length;
    const pendingNotificationsCount =
        financeOverview?.notifications.filter((n) => n.status === 'UNREAD_PENDING').length ?? 0;
    const pendingCount = pendingProposalsCount + pendingNotificationsCount;
    const activePeriod = periods[0] ?? null;

    return (
        <>
            <Head title="ArthaSarva | Asisten Rekonsiliasi & Jurnal Akuntansi" />

            <div className="min-h-dvh bg-(--bg) text-(--ink)">
                {/* Clean Header for Accountants */}
                <header className="sticky top-0 z-30 border-b-2 border-(--border-ui) bg-(--bg)/95">
                    <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
                        <div className="flex w-full min-w-0 items-center gap-3 sm:w-auto sm:flex-1">
                            <span
                                aria-hidden="true"
                                className="pixel-tile-assets flex h-11 w-11 shrink-0 items-center justify-center border-2 font-pixel text-lg font-bold shadow-[3px_3px_0_var(--shadow-hard)]"
                            >
                                AS
                            </span>
                            <div className="min-w-0 flex-1">
                                <div className="font-display text-base font-bold tracking-tight text-(--ink)">
                                    ArthaSarva
                                </div>
                                <div className="font-mono text-[11px] leading-snug wrap-break-word text-(--muted)">
                                    {bootstrap?.name ?? 'Toko Kue & Kopi Nusantara'} | Periode{' '}
                                    {activePeriod?.periodCode ?? '2026-12'}
                                </div>
                            </div>
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                            {pendingNotificationsCount > 0 && (
                                <button
                                    type="button"
                                    onClick={() => setActiveStep(2)}
                                    className="pixel-btn pixel-btn-assets px-3 py-2 text-xs"
                                >
                                    <PixelBellIcon className="h-3.5 w-3.5" />
                                    Notifikasi 1-Klik ({pendingNotificationsCount})
                                </button>
                            )}

                            <button
                                type="button"
                                onClick={() => setShowTechnicalModal(true)}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                            >
                                Log Proses AI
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
                                {resetting ? 'Mereset...' : 'Mulai Ulang Demo'}
                            </button>
                        </div>
                    </div>

                    {/* Always-Visible 3-Step Accounting Cycle Stepper */}
                    <div className="border-t border-(--border-subtle) bg-(--surface)">
                        <nav
                            aria-label="Tahapan siklus akuntansi"
                            className="mx-auto grid max-w-7xl grid-cols-1 gap-2 px-4 py-2.5 sm:grid-cols-3 sm:px-6"
                        >
                            <button
                                type="button"
                                onClick={() => setActiveStep(1)}
                                className={`flex min-h-[52px] items-center justify-between gap-2 border-2 px-3 py-2 text-left transition-colors ${
                                    activeStep === 1
                                        ? 'border-(--border-strong) bg-(--surface-alt) shadow-[3px_3px_0_var(--shadow-hard)]'
                                        : 'border-(--border-ui) bg-(--bg) hover:bg-(--surface-alt)'
                                }`}
                            >
                                <div className="flex items-center gap-2.5">
                                    <span className="pixel-tile-savings flex h-7 w-7 shrink-0 items-center justify-center border font-mono text-xs font-bold">
                                        1
                                    </span>
                                    <div>
                                        <div className="font-display text-xs font-bold text-(--ink)">
                                            Berkas & Rekonsiliasi AI
                                        </div>
                                        <div className="font-mono text-[11px] text-(--muted)">
                                            {documents.length} dokumen masuk
                                        </div>
                                    </div>
                                </div>
                            </button>

                            <button
                                type="button"
                                onClick={() => setActiveStep(2)}
                                className={`flex min-h-[52px] items-center justify-between gap-2 border-2 px-3 py-2 text-left transition-colors ${
                                    activeStep === 2
                                        ? 'border-(--border-strong) bg-(--surface-alt) shadow-[3px_3px_0_var(--shadow-hard)]'
                                        : 'border-(--border-ui) bg-(--bg) hover:bg-(--surface-alt)'
                                }`}
                            >
                                <div className="flex items-center gap-2.5">
                                    <span className="pixel-tile-assets flex h-7 w-7 shrink-0 items-center justify-center border font-mono text-xs font-bold">
                                        2
                                    </span>
                                    <div>
                                        <div className="font-display text-xs font-bold text-(--ink)">
                                            Periksa & Setujui Jurnal
                                        </div>
                                        <div className="font-mono text-[11px] text-(--muted)">
                                            {pendingCount > 0
                                                ? `${pendingCount} draft menunggu Anda`
                                                : proposals.length > 0
                                                  ? `${proposals.length} draft selesai`
                                                  : 'Belum ada draft'}
                                        </div>
                                    </div>
                                </div>
                                {pendingCount > 0 && (
                                    <span className="pixel-tile-assets border px-2 py-0.5 font-mono text-[11px] font-bold">
                                        {pendingCount}
                                    </span>
                                )}
                            </button>

                            <button
                                type="button"
                                onClick={() => setActiveStep(3)}
                                className={`flex min-h-[52px] items-center justify-between gap-2 border-2 px-3 py-2 text-left transition-colors ${
                                    activeStep === 3
                                        ? 'border-(--border-strong) bg-(--surface-alt) shadow-[3px_3px_0_var(--shadow-hard)]'
                                        : 'border-(--border-ui) bg-(--bg) hover:bg-(--surface-alt)'
                                }`}
                            >
                                <div className="flex items-center gap-2.5">
                                    <span className="pixel-tile-income flex h-7 w-7 shrink-0 items-center justify-center border font-mono text-xs font-bold">
                                        3
                                    </span>
                                    <div>
                                        <div className="font-display text-xs font-bold text-(--ink)">
                                            Laporan & Tutup Buku
                                        </div>
                                        <div className="font-mono text-[11px] text-(--muted)">
                                            {sakReport?.isBalanced ? 'Neraca Seimbang' : 'Cek Neraca'} |{' '}
                                            {activePeriod?.status ?? 'OPEN'}
                                        </div>
                                    </div>
                                </div>
                            </button>
                        </nav>
                    </div>
                </header>

                <main className="mx-auto flex max-w-7xl flex-col gap-6 px-4 py-6 sm:px-6">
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

                    {/* STEP 1: Upload Documents & Run AI Reconciliation */}
                    {activeStep === 1 && (
                        <section className="flex flex-col gap-5">
                            <div className="pixel-grid-bg pixel-panel-strong flex flex-col justify-between gap-4 p-5 lg:flex-row lg:items-center">
                                <div className="flex max-w-2xl flex-col gap-1.5">
                                    <div className="inline-block w-fit pixel-tile-assets border px-2 py-0.5 font-mono text-[11px] font-bold">
                                        LANGKAH 1 DARI 3
                                    </div>
                                    <h1 className="font-display text-xl font-bold text-(--ink) sm:text-2xl">
                                        Otomasi Keuangan, Pajak DJP & Rekonsiliasi AI
                                    </h1>
                                    <p className="text-sm leading-relaxed text-(--muted)">
                                        Agen AI menarik kewajiban dari sistem keuangan perusahaan & portal pajak resmi,
                                        mencocokkannya dengan saldo kas, menyiapkan berkas pembayaran CSV/ISO
                                        20022/Billing, lalu berhenti di gerbang notifikasi 1-klik sebelum eksekusi
                                        permanen.
                                    </p>
                                </div>

                                <div className="flex flex-col gap-2 sm:flex-row lg:shrink-0">
                                    <button
                                        type="button"
                                        disabled={startingRun || loadingWorkspace}
                                        onClick={handleStartReconciliation}
                                        className="pixel-btn pixel-btn-primary"
                                    >
                                        <PixelPlayIcon className="h-4 w-4" />
                                        {startingRun ? 'Agen Bekerja...' : 'Jalankan Agen AI Otonom'}
                                    </button>
                                    {(proposals.length > 0 || (financeOverview?.notifications.length ?? 0) > 0) && (
                                        <button
                                            type="button"
                                            onClick={() => setActiveStep(2)}
                                            className="pixel-btn pixel-btn-secondary"
                                        >
                                            Lanjut ke Gerbang 1-Klik ({pendingCount})
                                        </button>
                                    )}
                                </div>
                            </div>

                            <ConnectorsPanel
                                overview={financeOverview}
                                loading={loadingWorkspace}
                                onUpdateConnector={handleUpdateConnector}
                            />

                            <ReconcileProgressStrip
                                runDetail={activeRunDetail}
                                pendingCount={pendingCount}
                                onJumpToApprovals={() => setActiveStep(2)}
                            />

                            <DocumentInbox
                                workspaceId={workspaceId}
                                documents={documents}
                                loading={loadingWorkspace}
                                error={workspaceError}
                                uploading={uploading}
                                onRetry={initializeWorkspace}
                                onUploadFiles={handleUploadFiles}
                            />

                            {/* Optional Collapsed AI Settings */}
                            <div className="pixel-panel p-4">
                                <button
                                    type="button"
                                    onClick={() => setShowAdvancedAi((prev) => !prev)}
                                    className="font-mono text-xs font-bold text-(--muted) underline underline-offset-4 hover:text-(--ink)"
                                >
                                    {showAdvancedAi
                                        ? 'Tutup Pengaturan Instruksi AI & API Key Opsional'
                                        : 'Pengaturan Lanjutan: Ubah Instruksi AI atau Masukkan API Key Sendiri (Opsional)'}
                                </button>
                                {showAdvancedAi && (
                                    <div className="mt-4 grid grid-cols-1 gap-4 md:grid-cols-2">
                                        <div className="flex flex-col gap-1.5">
                                            <label
                                                htmlFor="agent-goal-input"
                                                className="font-mono text-xs font-bold text-(--ink)"
                                            >
                                                Catatan Fokus Pemeriksaan AI
                                            </label>
                                            <textarea
                                                id="agent-goal-input"
                                                rows={3}
                                                value={agentGoal}
                                                onChange={(e) => setAgentGoal(e.target.value)}
                                                className="w-full border-2 border-(--border-ui) bg-(--bg) px-3 py-2 text-sm leading-snug text-(--ink)"
                                            />
                                        </div>
                                        <div className="flex flex-col gap-1.5">
                                            <label
                                                htmlFor="byok-key-input"
                                                className="font-mono text-xs font-bold text-(--ink)"
                                            >
                                                API Key Gemini / OpenAI Sendiri (Opsional / Session Browser)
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
                                                placeholder="Kosongkan untuk memakai cache & kuota bawaan server"
                                                className="min-h-[44px] w-full border-2 border-(--border-ui) bg-(--bg) px-3 py-2 font-mono text-xs text-(--ink)"
                                            />
                                        </div>
                                    </div>
                                )}
                            </div>
                        </section>
                    )}

                    {/* STEP 2: Accountant Review & Approval Gate */}
                    {activeStep === 2 && (
                        <section className="flex flex-col gap-5">
                            <div className="pixel-panel-strong flex flex-wrap items-center justify-between gap-3 p-4">
                                <div>
                                    <div className="inline-block pixel-tile-assets border px-2 py-0.5 font-mono text-[11px] font-bold">
                                        LANGKAH 2 DARI 3
                                    </div>
                                    <h1 className="mt-1 font-display text-xl font-bold text-(--ink)">
                                        Periksa & Setujui Draft Jurnal Buatan AI
                                    </h1>
                                    <p className="text-sm text-(--muted)">
                                        Pilih satu baris draft di sebelah kiri, cocokkan dengan foto nota & mutasi bank
                                        di kanan, koreksi akun/nominal bila perlu, lalu klik Setujui atau Tolak. Tidak
                                        ada data yang masuk buku besar tanpa persetujuan Anda.
                                    </p>
                                </div>
                                <button
                                    type="button"
                                    onClick={() => setActiveStep(3)}
                                    className="pixel-btn pixel-btn-secondary max-w-full whitespace-normal text-center text-xs"
                                >
                                    Lihat Laporan Sementara (Langkah 3)
                                </button>
                            </div>

                            <NotificationGateBanner
                                workspaceId={workspaceId}
                                notifications={financeOverview?.notifications ?? []}
                                paymentBatches={financeOverview?.paymentBatches ?? []}
                                verifyingId={verifyingNotificationId}
                                onVerifyNotification={handleVerifyNotification}
                            />

                            <ProposalQueue
                                workspaceId={workspaceId}
                                proposals={proposals}
                                accounts={sakReport?.accounts ?? []}
                                loading={loadingWorkspace}
                                error={workspaceError}
                                submittingId={submittingProposalId}
                                onRetry={initializeWorkspace}
                                onJumpToDocuments={() => setActiveStep(1)}
                                onJumpToReports={() => setActiveStep(3)}
                                onDecide={handleDecideProposal}
                            />
                        </section>
                    )}

                    {/* STEP 3: Financial Statements, General Ledger & Close Period */}
                    {activeStep === 3 && (
                        <section className="flex flex-col gap-5">
                            <div className="pixel-panel-strong flex flex-wrap items-center justify-between gap-3 p-4">
                                <div>
                                    <div className="inline-block pixel-tile-income border px-2 py-0.5 font-mono text-[11px] font-bold">
                                        LANGKAH 3 DARI 3
                                    </div>
                                    <h1 className="mt-1 font-display text-xl font-bold text-(--ink)">
                                        Laporan Laba Rugi, Neraca & Tutup Buku
                                    </h1>
                                    <p className="text-sm text-(--muted)">
                                        Verifikasi keseimbangan Aset == Liabilitas + Ekuitas, cek seluruh jurnal umum
                                        terbuku, lalu kunci periode akuntansi agar tidak berubah lagi.
                                    </p>
                                </div>
                                <button
                                    type="button"
                                    onClick={() => setActiveStep(2)}
                                    className="pixel-btn pixel-btn-secondary shrink-0 text-xs"
                                >
                                    Kembali ke Langkah 2 ({pendingCount})
                                </button>
                            </div>

                            <SakEmkmReports
                                period={activePeriod}
                                report={sakReport}
                                auditLogs={auditLogs}
                                obligations={financeOverview?.obligations ?? []}
                                paymentBatches={financeOverview?.paymentBatches ?? []}
                                loading={loadingWorkspace}
                                error={workspaceError}
                                closing={closingPeriod}
                                onRetry={initializeWorkspace}
                                onJumpToApprovals={() => setActiveStep(2)}
                                onClosePeriod={handleClosePeriod}
                            />
                        </section>
                    )}
                </main>

                <footer className="mt-10 border-t-2 border-(--border-ui) bg-(--surface) px-4 py-5 sm:px-6">
                    <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 font-mono text-xs text-(--muted)">
                        <span>ArthaSarva | Asisten Akuntansi & Rekonsiliasi SAK EMKM</span>
                        <span>Laravel Rust v{laravelVersion} + PostgreSQL</span>
                    </div>
                </footer>
            </div>

            <AgentTechnicalModal
                open={showTechnicalModal}
                runDetail={activeRunDetail}
                onClose={() => setShowTechnicalModal(false)}
            />
        </>
    );
}

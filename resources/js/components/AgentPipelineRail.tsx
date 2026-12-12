import { useEffect, useState } from 'react';

import type { AgentRunDetail } from '../types/arthasarva';
import { PixelAlertIcon, PixelCheckIcon } from './PixelIcons';

const HUMAN_STEPS = [
    { index: 1, tool: 'extract_receipt_ocr', title: 'Membaca nominal & tanggal pada foto nota' },
    { index: 2, tool: 'normalize_bank_csv', title: 'Merapikan format mutasi bank ke Rupiah bulat' },
    { index: 3, tool: 'query_ledger_duplicates', title: 'Mengecek indikasi nota ganda pada buku besar' },
    { index: 4, tool: 'reconcile_and_trace_imbalance', title: 'Mencocokkan mutasi & mencari tukar digit' },
    { index: 5, tool: 'stage_proposed_actions', title: 'Menyiapkan draft jurnal untuk disetujui akuntan' },
    { index: 6, tool: 'finalize_agent_run', title: 'Menutup antrean setelah semua draft diputuskan' },
];

export function ReconcileProgressStrip({
    runDetail,
    pendingCount,
    onJumpToApprovals,
}: {
    runDetail: AgentRunDetail | null;
    pendingCount: number;
    onJumpToApprovals: () => void;
}) {
    if (!runDetail) {
        return null;
    }

    const stepsByTool = new Map(runDetail.steps.map((step) => [step.toolName, step]));
    const stageStep = stepsByTool.get('stage_proposed_actions');
    const aiSummary =
        stageStep && typeof stageStep.outputSummary?.aiSummary === 'string' ? stageStep.outputSummary.aiSummary : null;
    const isRunning = runDetail.run.status === 'QUEUED' || runDetail.run.status === 'RUNNING';

    return (
        <div className="pixel-panel-strong flex flex-col gap-3 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="font-display text-sm font-bold text-(--ink)">
                    {isRunning
                        ? 'Asisten AI sedang mencocokkan berkas Anda...'
                        : runDetail.run.status === 'AWAITING_HUMAN'
                          ? `Pemeriksaan selesai: ${pendingCount} draft jurnal siap Anda periksa`
                          : runDetail.run.status === 'COMPLETED'
                            ? 'Siklus pemeriksaan AI & persetujuan akuntan selesai'
                            : 'Status Pemeriksaan AI'}
                </div>
                <span
                    className={`border px-2.5 py-0.5 font-mono text-xs font-bold ${
                        runDetail.run.status === 'COMPLETED'
                            ? 'pixel-tile-income'
                            : runDetail.run.status === 'FAILED'
                              ? 'pixel-tile-expenses'
                              : runDetail.run.status === 'AWAITING_HUMAN'
                                ? 'pixel-tile-assets'
                                : 'pixel-tile-savings'
                    }`}
                >
                    {runDetail.run.status === 'AWAITING_HUMAN'
                        ? 'MENUNGGU PERSETUJUAN'
                        : runDetail.run.status === 'COMPLETED'
                          ? 'SELESAI'
                          : runDetail.run.status === 'FAILED'
                            ? 'GAGAL'
                            : 'MEMPROSES'}
                </span>
            </div>

            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
                {HUMAN_STEPS.map((slot) => {
                    const recorded = stepsByTool.get(slot.tool);
                    return (
                        <div
                            key={slot.tool}
                            className={`flex items-center gap-2 border px-2.5 py-2 text-xs ${
                                recorded
                                    ? 'border-(--border-strong) bg-(--bg)'
                                    : 'border-(--border-subtle) bg-(--surface)'
                            }`}
                        >
                            <span
                                className={`flex h-6 w-6 shrink-0 items-center justify-center border font-mono text-[11px] font-bold ${
                                    recorded
                                        ? recorded.status === 'ERROR'
                                            ? 'pixel-tile-expenses'
                                            : 'pixel-tile-income'
                                        : 'border-(--border-ui) bg-(--surface-alt) text-(--muted)'
                                }`}
                            >
                                {slot.index}
                            </span>
                            <span className="min-w-0 text-(--ink)">{slot.title}</span>
                        </div>
                    );
                })}
            </div>

            {aiSummary && (
                <div className="border border-(--border-ui) bg-(--bg) p-3 text-xs leading-relaxed text-(--ink)">
                    <strong className="font-mono text-[11px] text-(--muted)">RINGKASAN HASIL AI: </strong>
                    {aiSummary}
                </div>
            )}

            {runDetail.run.status === 'AWAITING_HUMAN' && pendingCount > 0 && (
                <div>
                    <button type="button" onClick={onJumpToApprovals} className="pixel-btn pixel-btn-assets text-xs">
                        Buka Langkah 2: Periksa {pendingCount} Draft Jurnal
                    </button>
                </div>
            )}
        </div>
    );
}

export function AgentTechnicalModal({
    open,
    runDetail,
    onClose,
}: {
    open: boolean;
    runDetail: AgentRunDetail | null;
    onClose: () => void;
}) {
    const [expandedStep, setExpandedStep] = useState<string | null>(null);

    useEffect(() => {
        if (!open) {
            return;
        }
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                onClose();
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [open, onClose]);

    if (!open) {
        return null;
    }

    const stepsByTool = new Map((runDetail?.steps ?? []).map((step) => [step.toolName, step]));

    return (
        <div
            role="dialog"
            aria-modal="true"
            aria-label="Log Teknis Workflow ReconcilePeriodV1"
            className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4"
            onClick={onClose}
        >
            <div
                className="pixel-panel-strong flex max-h-[90dvh] w-full max-w-3xl flex-col gap-4 overflow-y-auto p-5"
                onClick={(event) => event.stopPropagation()}
            >
                <div className="flex flex-wrap items-center justify-between gap-3 border-b-2 border-(--border-subtle) pb-3">
                    <div>
                        <div className="font-mono text-[11px] font-bold text-(--muted)">
                            INSPEKSI TEKNIS DURABLE WORKFLOW
                        </div>
                        <h3 className="font-display text-lg font-bold text-(--ink)">ReconcilePeriodV1 Trace</h3>
                    </div>
                    <button type="button" onClick={onClose} className="pixel-btn pixel-btn-secondary px-3 py-1 text-xs">
                        Tutup (Esc)
                    </button>
                </div>

                {!runDetail ? (
                    <p className="text-sm text-(--muted)">
                        Belum ada eksekusi agen pada sesi ini. Jalankan rekonsiliasi pada Langkah 1 terlebih dahulu.
                    </p>
                ) : (
                    <>
                        <div className="border border-(--border-ui) bg-(--bg) p-3 font-mono text-xs text-(--ink)">
                            <div>STATUS: {runDetail.run.status}</div>
                            <div className="mt-1">GOAL: {runDetail.run.goal}</div>
                        </div>

                        <ol className="flex flex-col gap-2">
                            {HUMAN_STEPS.map((slot) => {
                                const recorded = stepsByTool.get(slot.tool);
                                const isExpanded = recorded ? expandedStep === recorded.id : false;

                                return (
                                    <li key={slot.tool} className="border border-(--border-ui) bg-(--bg) px-3 py-2">
                                        <div className="flex flex-wrap items-center justify-between gap-2">
                                            <div className="flex items-center gap-2">
                                                <span className="font-mono text-xs font-bold text-(--ink)">
                                                    {String(slot.index).padStart(2, '0')}. {slot.tool}
                                                </span>
                                            </div>

                                            <div className="flex items-center gap-2 font-mono text-[11px]">
                                                {recorded ? (
                                                    <>
                                                        <span className="text-(--muted)">{recorded.latencyMs} ms</span>
                                                        <span
                                                            className={`inline-flex items-center gap-1 border px-1.5 py-0.5 font-bold ${
                                                                recorded.status === 'OK'
                                                                    ? 'pixel-tile-income'
                                                                    : 'pixel-tile-expenses'
                                                            }`}
                                                        >
                                                            {recorded.status === 'OK' ? (
                                                                <PixelCheckIcon className="h-3 w-3" />
                                                            ) : (
                                                                <PixelAlertIcon className="h-3 w-3" />
                                                            )}
                                                            {recorded.status}
                                                        </span>
                                                        <button
                                                            type="button"
                                                            onClick={() =>
                                                                setExpandedStep((prev) =>
                                                                    prev === recorded.id ? null : recorded.id,
                                                                )
                                                            }
                                                            className="border border-(--border-ui) px-1.5 py-0.5 text-(--ink)"
                                                        >
                                                            {isExpanded ? 'Tutup' : 'JSON'}
                                                        </button>
                                                    </>
                                                ) : (
                                                    <span className="text-(--muted)">MENUNGGU</span>
                                                )}
                                            </div>
                                        </div>

                                        {recorded && isExpanded && (
                                            <pre className="mt-2 overflow-x-auto border border-(--border-subtle) bg-(--surface) p-2 font-mono text-[11px] text-(--muted)">
                                                {JSON.stringify(recorded.outputSummary, null, 2)}
                                            </pre>
                                        )}
                                    </li>
                                );
                            })}
                        </ol>
                    </>
                )}
            </div>
        </div>
    );
}

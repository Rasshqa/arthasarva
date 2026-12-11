import { useEffect, useState } from 'react';

import { fetchDocumentBlobUrl, formatIdr } from '../lib/api';
import type { AccountRecord, AuditLogItem, ProposalItem, ProposedLine, RiskLevel, ViewMode } from '../types/arthasarva';
import { PixelAlertIcon, PixelCheckIcon, PixelDocIcon, PixelZoomIcon } from './PixelIcons';

interface ProposalQueueProps {
    workspaceId: string;
    proposals: ProposalItem[];
    auditLogs: AuditLogItem[];
    accounts: AccountRecord[];
    viewMode: ViewMode;
    loading: boolean;
    error: string | null;
    submittingId: string | null;
    onRetry: () => void;
    onDecide: (
        proposalId: string,
        action: 'APPROVE' | 'EDIT_AND_APPROVE' | 'REJECT',
        payload?: { editedLines?: ProposedLine[]; reason?: string },
    ) => Promise<void>;
}

function RiskBadge({ risk }: { risk: RiskLevel }) {
    if (risk === 'HIGH') {
        return (
            <span className="inline-flex items-center gap-1.5 border-2 border-(--border-strong) bg-(--slab-bg) px-2.5 py-1 font-mono text-xs font-bold text-(--slab-ink)">
                <PixelAlertIcon className="h-3.5 w-3.5" />
                RISIKO TINGGI
            </span>
        );
    }
    if (risk === 'MEDIUM') {
        return (
            <span className="pixel-hatch inline-flex items-center gap-1.5 border-2 border-(--border-strong) px-2.5 py-1 font-mono text-xs font-bold text-(--ink)">
                <PixelAlertIcon className="h-3.5 w-3.5" />
                RISIKO SEDANG
            </span>
        );
    }
    return (
        <span className="inline-flex items-center gap-1.5 border border-(--border-ui) bg-(--surface) px-2.5 py-1 font-mono text-xs font-medium text-(--ink)">
            <PixelCheckIcon className="h-3.5 w-3.5" />
            RISIKO RENDAH
        </span>
    );
}

function ConfidenceMeterBar({ score }: { score: number }) {
    const pct = Math.max(0, Math.min(100, Math.round(score * 100)));
    const filledSegments = Math.round(pct / 10);
    const belowThreshold = score < 0.85;

    return (
        <div className="border-2 border-(--border-ui) bg-(--bg) p-3">
            <div className="mb-1.5 flex items-center justify-between gap-2 font-mono text-xs">
                <span className="font-bold text-(--ink)">KEYAKINAN EKSTRAKSI OCR</span>
                <span className="font-bold text-(--ink)">
                    {(score * 100).toFixed(1)}% {belowThreshold ? '(DI BAWAH AMBANG 85%)' : '(DI ATAS AMBANG 85%)'}
                </span>
            </div>
            <div className="relative flex gap-1" role="meter" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
                {Array.from({ length: 10 }, (_, idx) => {
                    const active = idx < filledSegments;
                    return (
                        <div
                            key={idx}
                            className={`h-3 flex-1 border border-(--border-strong) ${
                                active ? 'bg-(--slab-bg)' : 'bg-(--surface)'
                            }`}
                        />
                    );
                })}
            </div>
            <div className="mt-1 flex justify-between font-mono text-[10px] text-(--muted)">
                <span>0%</span>
                <span>BATAS Tinjau Ulang: 85%</span>
                <span>100%</span>
            </div>
        </div>
    );
}

function TranspositionDiffCard({ receiptAmount, bankAmount }: { receiptAmount: number; bankAmount: number }) {
    const aDigits = String(Math.abs(receiptAmount));
    const bDigits = String(Math.abs(bankAmount));
    const maxLen = Math.max(aDigits.length, bDigits.length);
    const aPadded = aDigits.padStart(maxLen, '0').split('');
    const bPadded = bDigits.padStart(maxLen, '0').split('');
    const delta = Math.abs(receiptAmount - bankAmount);

    return (
        <div className="border-2 border-(--border-strong) bg-(--bg) p-3.5">
            <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 font-mono text-xs font-bold text-(--ink)">
                    <PixelAlertIcon className="h-3.5 w-3.5" />
                    DIFF DIGIT TRANSPOSISI (SELISIH HABIS DIBAGI 9)
                </span>
                <span className="border border-(--border-ui) bg-(--surface) px-2 py-0.5 font-mono text-[11px] font-bold text-(--ink)">
                    SELISIH: {formatIdr(delta)}
                </span>
            </div>

            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <div className="border border-(--border-ui) bg-(--surface) p-2.5">
                    <div className="mb-1.5 font-mono text-[10px] font-bold text-(--muted)">
                        ANGKA NOTA (OCR): {formatIdr(receiptAmount)}
                    </div>
                    <div className="flex flex-wrap gap-1 font-mono text-xs font-bold">
                        {aPadded.map((digit, idx) => {
                            const mismatch = digit !== bPadded[idx];
                            return (
                                <span
                                    key={`nota-${idx}`}
                                    className={`inline-flex h-7 w-6 items-center justify-center border ${
                                        mismatch
                                            ? 'border-(--border-strong) bg-(--slab-bg) text-(--slab-ink)'
                                            : 'border-(--border-ui) bg-(--bg) text-(--ink)'
                                    }`}
                                >
                                    {digit}
                                </span>
                            );
                        })}
                    </div>
                </div>

                <div className="border border-(--border-ui) bg-(--surface) p-2.5">
                    <div className="mb-1.5 font-mono text-[10px] font-bold text-(--muted)">
                        ANGKA MUTASI BANK: {formatIdr(bankAmount)}
                    </div>
                    <div className="flex flex-wrap gap-1 font-mono text-xs font-bold">
                        {bPadded.map((digit, idx) => {
                            const mismatch = digit !== aPadded[idx];
                            return (
                                <span
                                    key={`bank-${idx}`}
                                    className={`inline-flex h-7 w-6 items-center justify-center border ${
                                        mismatch
                                            ? 'border-(--border-strong) bg-(--slab-bg) text-(--slab-ink)'
                                            : 'border-(--border-ui) bg-(--bg) text-(--ink)'
                                    }`}
                                >
                                    {digit}
                                </span>
                            );
                        })}
                    </div>
                </div>
            </div>
        </div>
    );
}

function AuthenticatedReceiptPreview({
    workspaceId,
    fileUrl,
    alt,
}: {
    workspaceId: string;
    fileUrl: string;
    alt: string;
}) {
    const [blobUrl, setBlobUrl] = useState<string | null>(null);
    const [imgError, setImgError] = useState<string | null>(null);
    const [zoomed, setZoomed] = useState(false);

    useEffect(() => {
        let active = true;
        let objectUrl: string | null = null;
        setImgError(null);
        setBlobUrl(null);

        fetchDocumentBlobUrl(fileUrl, workspaceId)
            .then((url) => {
                if (!active) {
                    URL.revokeObjectURL(url);
                    return;
                }
                objectUrl = url;
                setBlobUrl(url);
            })
            .catch(() => {
                if (active) {
                    setImgError('Berkas bukti tidak dapat dimuat dari volume server.');
                }
            });

        return () => {
            active = false;
            if (objectUrl) {
                URL.revokeObjectURL(objectUrl);
            }
        };
    }, [fileUrl, workspaceId]);

    useEffect(() => {
        if (!zoomed) {
            return;
        }
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setZoomed(false);
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [zoomed]);

    if (imgError) {
        return (
            <div className="border border-(--border-ui) bg-(--surface) p-4 font-mono text-xs text-(--ink)">
                {imgError}
            </div>
        );
    }

    if (!blobUrl) {
        return (
            <div className="flex h-48 items-center justify-center border border-(--border-ui) bg-(--surface) font-mono text-xs text-(--muted)">
                Memuat gambar bukti nota...
            </div>
        );
    }

    return (
        <div>
            <div className="mb-2 flex items-center justify-between gap-2">
                <span className="font-mono text-xs text-(--muted)">BUKTI DOKUMEN LOKAL</span>
                <button
                    type="button"
                    onClick={() => setZoomed(true)}
                    className="pixel-btn pixel-btn-secondary px-3 py-1.5 text-xs"
                >
                    <PixelZoomIcon className="h-3.5 w-3.5" />
                    Perbesar Bukti
                </button>
            </div>
            <div className="overflow-hidden border-2 border-(--border-ui) bg-(--bg) p-2">
                <img src={blobUrl} alt={alt} className="pixel-img mx-auto max-h-64 w-auto object-contain" />
            </div>

            {zoomed && (
                <div
                    role="dialog"
                    aria-modal="true"
                    aria-label="Pratinjau Bukti Nota Diperbesar"
                    className="fixed inset-0 z-50 flex items-center justify-center bg-black/85 p-4"
                    onClick={() => setZoomed(false)}
                >
                    <div
                        className="pixel-panel-strong max-h-[90dvh] w-full max-w-2xl overflow-auto p-4"
                        onClick={(event) => event.stopPropagation()}
                    >
                        <div className="mb-3 flex items-center justify-between gap-4 border-b border-(--border-subtle) pb-2">
                            <span className="font-mono text-xs font-bold text-(--ink)">{alt}</span>
                            <button
                                type="button"
                                onClick={() => setZoomed(false)}
                                className="pixel-btn pixel-btn-primary px-3 py-1 text-xs"
                            >
                                Tutup (Esc)
                            </button>
                        </div>
                        <img src={blobUrl} alt={alt} className="pixel-img mx-auto w-full max-w-lg object-contain" />
                    </div>
                </div>
            )}
        </div>
    );
}

export function ProposalQueue({
    workspaceId,
    proposals,
    auditLogs,
    accounts,
    viewMode,
    loading,
    error,
    submittingId,
    onRetry,
    onDecide,
}: ProposalQueueProps) {
    const [selectedId, setSelectedId] = useState<string | null>(null);
    const [editing, setEditing] = useState(false);
    const [draftLines, setDraftLines] = useState<ProposedLine[]>([]);
    const [rejectReason, setRejectReason] = useState('');

    const pending = proposals.filter((p) => p.status === 'PENDING_REVIEW');
    const resolved = proposals.filter((p) => p.status !== 'PENDING_REVIEW');
    const selected = pending.find((p) => p.id === selectedId) ?? pending[0] ?? resolved[0] ?? null;

    useEffect(() => {
        if (!selected) {
            setDraftLines([]);
            setEditing(false);
            return;
        }
        const initialLines = (selected.proposedLines?.lines ?? []).map((line) => ({
            accountCode: line.accountCode,
            accountName: line.accountName,
            debitIdr: Number(line.debitIdr) || 0,
            creditIdr: Number(line.creditIdr) || 0,
        }));
        setDraftLines(initialLines);
        setEditing(false);
        setRejectReason('');
    }, [selected?.id]);

    const totalDebit = draftLines.reduce((acc, l) => acc + (Number(l.debitIdr) || 0), 0);
    const totalCredit = draftLines.reduce((acc, l) => acc + (Number(l.creditIdr) || 0), 0);
    const isBalanced = draftLines.length >= 2 && totalDebit > 0 && totalDebit === totalCredit;

    if (loading) {
        return (
            <div className="pixel-panel p-6 font-mono text-sm text-(--muted)">
                Memuat antrean persetujuan Human-in-the-Loop dan catatan audit...
            </div>
        );
    }

    if (error) {
        return (
            <div className="pixel-panel-strong flex flex-col gap-3 p-6">
                <p className="font-mono text-sm font-bold text-(--ink)">Gagal Memuat Antrean Persetujuan</p>
                <p className="text-sm text-(--muted)">{error}</p>
                <div>
                    <button type="button" onClick={onRetry} className="pixel-btn pixel-btn-primary">
                        Muat Ulang Antrean
                    </button>
                </div>
            </div>
        );
    }

    if (proposals.length === 0) {
        return (
            <div className="pixel-panel p-6">
                <h3 className="font-display text-lg font-bold text-(--ink)">Antrean Persetujuan Masih Kosong</h3>
                <p className="mt-2 max-w-2xl text-sm text-(--muted)">
                    Agen AI tidak boleh menulis langsung ke buku besar. Klik{' '}
                    <strong className="text-(--ink)">Jalankan Rekonsiliasi Agen</strong> agar sistem mengekstrak nota,
                    mencocokkan mutasi bank, dan menyiapkan usulan jurnal untuk Anda tinjau di sini.
                </p>
            </div>
        );
    }

    return (
        <div className="flex flex-col gap-6">
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
                {/* Left selector list */}
                <div className="flex min-w-0 flex-col gap-2 lg:col-span-4">
                    <div className="flex items-center justify-between border-b-2 border-(--border-ui) pb-2">
                        <span className="font-mono text-xs font-bold text-(--ink)">
                            MENUNGGU KEPUTUSAN ({pending.length})
                        </span>
                        <span className="font-mono text-xs text-(--muted)">SELESAI ({resolved.length})</span>
                    </div>

                    <div className="flex max-h-[540px] flex-col gap-2 overflow-y-auto pr-1">
                        {proposals.map((item) => {
                            const isSelected = selected?.id === item.id;
                            const isPending = item.status === 'PENDING_REVIEW';
                            return (
                                <button
                                    key={item.id}
                                    type="button"
                                    onClick={() => setSelectedId(item.id)}
                                    className={`flex min-h-[64px] w-full shrink-0 flex-col gap-2 border-2 p-3 text-left transition-colors ${
                                        isSelected
                                            ? 'border-(--border-strong) bg-(--surface-alt) shadow-[4px_4px_0_var(--shadow-hard)]'
                                            : 'border-(--border-ui) bg-(--surface) hover:bg-(--surface-alt)'
                                    }`}
                                >
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <RiskBadge risk={item.riskLevel} />
                                        <span className="font-mono text-xs text-(--muted)">
                                            {isPending ? 'PENDING' : item.status}
                                        </span>
                                    </div>
                                    <div className="text-sm font-semibold wrap-break-word text-(--ink)">
                                        {item.proposedLines?.memo ?? 'Usulan Jurnal Rekonsiliasi'}
                                    </div>
                                    <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs text-(--muted)">
                                        <span>OCR {(item.confidenceScore * 100).toFixed(0)}%</span>
                                        {item.anomalyFlags.length > 0 && (
                                            <span className="wrap-break-word">{item.anomalyFlags.join(', ')}</span>
                                        )}
                                    </div>
                                </button>
                            );
                        })}
                    </div>
                </div>

                {/* Right split-screen evidence + decision editor */}
                <div className="min-w-0 lg:col-span-8">
                    {selected && (
                        <div className="pixel-panel-strong flex flex-col gap-5 p-4 sm:p-6">
                            <div className="flex flex-wrap items-start justify-between gap-3 border-b-2 border-(--border-subtle) pb-4">
                                <div className="flex flex-col gap-1">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <RiskBadge risk={selected.riskLevel} />
                                        <span className="border border-(--border-ui) px-2 py-0.5 font-mono text-xs text-(--ink)">
                                            {selected.proposalType}
                                        </span>
                                        <span
                                            className={`border px-2 py-0.5 font-mono text-xs ${
                                                selected.confidenceScore < 0.85
                                                    ? 'border-(--border-strong) font-bold text-(--ink)'
                                                    : 'border-(--border-ui) text-(--muted)'
                                            }`}
                                        >
                                            CONFIDENCE {(selected.confidenceScore * 100).toFixed(1)}%
                                        </span>
                                    </div>
                                    <h3 className="mt-1 font-display text-lg font-bold text-(--ink)">
                                        {selected.proposedLines?.memo ?? 'Usulan Entri Jurnal'}
                                    </h3>
                                </div>
                                <span className="border border-(--border-ui) bg-(--bg) px-2.5 py-1 font-mono text-xs text-(--ink)">
                                    STATUS: {selected.status}
                                </span>
                            </div>

                            {/* Split Evidence + Explanation */}
                            <div className="grid grid-cols-1 gap-5 md:grid-cols-2">
                                <div className="flex flex-col gap-3">
                                    {selected.fileUrl ? (
                                        <AuthenticatedReceiptPreview
                                            workspaceId={workspaceId}
                                            fileUrl={selected.fileUrl}
                                            alt={
                                                (selected.sourceDocument?.extractedPayload?.filename as string) ??
                                                'Bukti Nota'
                                            }
                                        />
                                    ) : (
                                        <div className="flex flex-col gap-2 border-2 border-(--border-ui) bg-(--surface) p-4">
                                            <div className="flex items-center gap-2 font-mono text-xs font-bold text-(--ink)">
                                                <PixelDocIcon className="h-4 w-4" />
                                                SUMBER: MUTASI REKENING BANK
                                            </div>
                                            <p className="text-xs text-(--muted)">
                                                Tidak ada lampiran gambar nota untuk baris ini. Verifikasi berdasarkan
                                                baris mutasi bank di bawah.
                                            </p>
                                        </div>
                                    )}

                                    {selected.bankTransaction && (
                                        <div className="border-2 border-(--border-ui) bg-(--bg) p-3">
                                            <div className="mb-1 font-mono text-xs font-bold text-(--muted)">
                                                BARIS MUTASI BANK TERKAIT
                                            </div>
                                            <div className="text-sm font-semibold text-(--ink)">
                                                {selected.bankTransaction.description}
                                            </div>
                                            <div className="mt-1 flex flex-wrap items-center justify-between gap-2 font-mono text-xs text-(--ink)">
                                                <span>{selected.bankTransaction.txDate}</span>
                                                <span className="tabular-idr font-bold">
                                                    {formatIdr(selected.bankTransaction.amountIdr)} (
                                                    {selected.bankTransaction.direction})
                                                </span>
                                            </div>
                                        </div>
                                    )}
                                </div>

                                <div className="flex flex-col gap-3">
                                    <ConfidenceMeterBar score={selected.confidenceScore} />

                                    <div className="border-2 border-(--border-ui) bg-(--bg) p-3.5">
                                        <div className="mb-1 font-mono text-xs font-bold text-(--muted)">
                                            {viewMode === 'plain'
                                                ? 'PENJELASAN RINGKAS (MODE PEMILIK USAHA)'
                                                : 'DIAGNOSIS AKUNTANSI & ANOMALI (MODE AKUNTAN)'}
                                        </div>
                                        <p className="text-sm leading-relaxed text-(--ink)">
                                            {selected.explanationText}
                                        </p>
                                        {viewMode === 'accountant' && (
                                            <div className="mt-2 border-t border-(--border-subtle) pt-2 font-mono text-xs break-all text-(--muted)">
                                                Wait Token: {selected.waitToken}
                                            </div>
                                        )}
                                    </div>

                                    {selected.anomalyFlags.includes('TRANSPOSITION_SWAP') &&
                                        typeof selected.sourceDocument?.extractedPayload?.amountIdr === 'number' &&
                                        selected.bankTransaction && (
                                            <TranspositionDiffCard
                                                receiptAmount={Number(
                                                    selected.sourceDocument.extractedPayload.amountIdr,
                                                )}
                                                bankAmount={selected.bankTransaction.amountIdr}
                                            />
                                        )}

                                    {selected.anomalyFlags.length > 0 && (
                                        <div className="flex flex-wrap gap-2">
                                            {selected.anomalyFlags.map((flag) => (
                                                <span
                                                    key={flag}
                                                    className="border border-(--border-strong) bg-(--surface) px-2 py-0.5 font-mono text-xs font-semibold text-(--ink)"
                                                >
                                                    FLAG: {flag}
                                                </span>
                                            ))}
                                        </div>
                                    )}
                                </div>
                            </div>

                            {/* Double-Entry Table */}
                            <div className="border-2 border-(--border-ui) bg-(--bg) p-3">
                                <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
                                    <span className="font-mono text-xs font-bold text-(--ink)">
                                        BARIS JURNAL SAK EMKM (INTEGER IDR)
                                    </span>
                                    {selected.status === 'PENDING_REVIEW' && (
                                        <button
                                            type="button"
                                            onClick={() => setEditing((prev) => !prev)}
                                            className="pixel-btn pixel-btn-secondary px-3 py-1 text-xs"
                                        >
                                            {editing ? 'Batal Edit Baris' : 'Ubah Akun / Nominal'}
                                        </button>
                                    )}
                                </div>

                                <div className="overflow-x-auto">
                                    <table className="w-full min-w-[460px] border-collapse text-left text-sm">
                                        <thead>
                                            <tr className="border-b-2 border-(--border-ui) font-mono text-xs text-(--muted)">
                                                <th className="py-2 pr-3">AKUN SAK EMKM</th>
                                                <th className="py-2 pr-3 text-right">DEBIT (IDR)</th>
                                                <th className="py-2 text-right">KREDIT (IDR)</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {draftLines.map((line, idx) => (
                                                <tr
                                                    key={`${idx}-${line.accountCode}`}
                                                    className="border-b border-(--border-subtle)"
                                                >
                                                    <td className="py-2 pr-3">
                                                        {editing ? (
                                                            <select
                                                                aria-label={`Pilih akun baris ${idx + 1}`}
                                                                value={line.accountCode}
                                                                onChange={(e) => {
                                                                    const next = [...draftLines];
                                                                    const acc = accounts.find(
                                                                        (a) => a.code === e.target.value,
                                                                    );
                                                                    next[idx] = {
                                                                        ...next[idx],
                                                                        accountCode: e.target.value,
                                                                        accountName: acc?.name ?? e.target.value,
                                                                    };
                                                                    setDraftLines(next);
                                                                }}
                                                                className="min-h-[40px] w-full border border-(--border-ui) bg-(--surface) px-2 py-1 font-mono text-xs text-(--ink)"
                                                            >
                                                                {accounts.map((acc) => (
                                                                    <option key={acc.code} value={acc.code}>
                                                                        {acc.code} - {acc.name}
                                                                    </option>
                                                                ))}
                                                            </select>
                                                        ) : (
                                                            <span className="font-mono text-xs text-(--ink)">
                                                                {line.accountCode} -{' '}
                                                                {line.accountName ??
                                                                    accounts.find((a) => a.code === line.accountCode)
                                                                        ?.name ??
                                                                    'Akun'}
                                                            </span>
                                                        )}
                                                    </td>
                                                    <td className="tabular-idr py-2 pr-3 text-right">
                                                        {editing ? (
                                                            <input
                                                                type="number"
                                                                min={0}
                                                                step={1}
                                                                aria-label={`Debit baris ${idx + 1}`}
                                                                value={line.debitIdr}
                                                                onChange={(e) => {
                                                                    const val = Math.max(
                                                                        0,
                                                                        Math.trunc(Number(e.target.value) || 0),
                                                                    );
                                                                    const next = [...draftLines];
                                                                    next[idx] = {
                                                                        ...next[idx],
                                                                        debitIdr: val,
                                                                        creditIdr: val > 0 ? 0 : next[idx].creditIdr,
                                                                    };
                                                                    setDraftLines(next);
                                                                }}
                                                                className="min-h-[40px] w-32 border border-(--border-ui) bg-(--surface) px-2 py-1 text-right font-mono text-xs text-(--ink)"
                                                            />
                                                        ) : (
                                                            <span className="text-(--ink)">
                                                                {line.debitIdr > 0 ? formatIdr(line.debitIdr) : '-'}
                                                            </span>
                                                        )}
                                                    </td>
                                                    <td className="tabular-idr py-2 text-right">
                                                        {editing ? (
                                                            <input
                                                                type="number"
                                                                min={0}
                                                                step={1}
                                                                aria-label={`Kredit baris ${idx + 1}`}
                                                                value={line.creditIdr}
                                                                onChange={(e) => {
                                                                    const val = Math.max(
                                                                        0,
                                                                        Math.trunc(Number(e.target.value) || 0),
                                                                    );
                                                                    const next = [...draftLines];
                                                                    next[idx] = {
                                                                        ...next[idx],
                                                                        creditIdr: val,
                                                                        debitIdr: val > 0 ? 0 : next[idx].debitIdr,
                                                                    };
                                                                    setDraftLines(next);
                                                                }}
                                                                className="min-h-[40px] w-32 border border-(--border-ui) bg-(--surface) px-2 py-1 text-right font-mono text-xs text-(--ink)"
                                                            />
                                                        ) : (
                                                            <span className="text-(--ink)">
                                                                {line.creditIdr > 0 ? formatIdr(line.creditIdr) : '-'}
                                                            </span>
                                                        )}
                                                    </td>
                                                </tr>
                                            ))}
                                        </tbody>
                                        <tfoot>
                                            <tr className="font-mono text-xs font-bold text-(--ink)">
                                                <td className="pt-2.5">
                                                    TOTAL {isBalanced ? '[SEIMBANG]' : '[TIDAK SEIMBANG]'}
                                                </td>
                                                <td className="tabular-idr pt-2.5 pr-3 text-right">
                                                    {formatIdr(totalDebit)}
                                                </td>
                                                <td className="tabular-idr pt-2.5 text-right">
                                                    {formatIdr(totalCredit)}
                                                </td>
                                            </tr>
                                        </tfoot>
                                    </table>
                                </div>
                            </div>

                            {/* Decision Controls */}
                            {selected.status === 'PENDING_REVIEW' && (
                                <div className="flex flex-col gap-3 border-t-2 border-(--border-subtle) pt-4">
                                    <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
                                        <input
                                            type="text"
                                            value={rejectReason}
                                            onChange={(e) => setRejectReason(e.target.value)}
                                            placeholder="Catatan alasan (opsional jika ditolak, mis. nota duplikat)"
                                            aria-label="Catatan alasan penolakan"
                                            className="min-h-[44px] flex-1 border-2 border-(--border-ui) bg-(--bg) px-3 py-2 text-sm text-(--ink) placeholder:text-(--muted)"
                                        />
                                    </div>
                                    <div className="flex flex-wrap items-center gap-3">
                                        {editing ? (
                                            <button
                                                type="button"
                                                disabled={!isBalanced || submittingId === selected.id}
                                                onClick={() =>
                                                    onDecide(selected.id, 'EDIT_AND_APPROVE', {
                                                        editedLines: draftLines,
                                                    })
                                                }
                                                className="pixel-btn pixel-btn-primary"
                                            >
                                                <PixelCheckIcon className="h-4 w-4" />
                                                {submittingId === selected.id
                                                    ? 'Menyimpan...'
                                                    : 'Simpan Perubahan & Setujui'}
                                            </button>
                                        ) : (
                                            <button
                                                type="button"
                                                disabled={
                                                    selected.proposalType === 'DUPLICATE_FLAG' ||
                                                    submittingId === selected.id
                                                }
                                                onClick={() => onDecide(selected.id, 'APPROVE')}
                                                className="pixel-btn pixel-btn-primary"
                                            >
                                                <PixelCheckIcon className="h-4 w-4" />
                                                {submittingId === selected.id
                                                    ? 'Memproses...'
                                                    : selected.proposalType === 'DUPLICATE_FLAG'
                                                      ? 'Duplikat Wajib Ditolak'
                                                      : 'Setujui & Bukukan'}
                                            </button>
                                        )}

                                        <button
                                            type="button"
                                            disabled={submittingId === selected.id}
                                            onClick={() =>
                                                onDecide(selected.id, 'REJECT', {
                                                    reason:
                                                        rejectReason.trim() ||
                                                        'Ditolak oleh peninjau pada antrean HITL.',
                                                })
                                            }
                                            className="pixel-btn pixel-btn-secondary"
                                        >
                                            Tolak Proposal
                                        </button>
                                    </div>
                                </div>
                            )}
                        </div>
                    )}
                </div>
            </div>

            {/* Immutable Audit Log */}
            <div className="pixel-panel p-4 sm:p-5">
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-b border-(--border-subtle) pb-2">
                    <h3 className="font-display text-base font-bold text-(--ink)">
                        CATATAN AUDIT HITL (IMMUTABLE AUDIT LOG)
                    </h3>
                    <span className="font-mono text-xs text-(--muted)">{auditLogs.length} ENTITAS TERCATAT</span>
                </div>
                {auditLogs.length === 0 ? (
                    <p className="text-sm text-(--muted)">
                        Belum ada keputusan persetujuan atau penutupan periode yang tercatat.
                    </p>
                ) : (
                    <div className="overflow-x-auto">
                        <table className="w-full min-w-[540px] border-collapse text-left font-mono text-xs">
                            <thead>
                                <tr className="border-b border-(--border-ui) text-(--muted)">
                                    <th className="py-2 pr-3">AKSI</th>
                                    <th className="py-2 pr-3">ENTITAS</th>
                                    <th className="py-2 pr-3">IDEMPOTENCY KEY</th>
                                    <th className="py-2">WAKTU</th>
                                </tr>
                            </thead>
                            <tbody>
                                {auditLogs.map((log) => (
                                    <tr key={log.id} className="border-b border-(--border-subtle) text-(--ink)">
                                        <td className="py-2 pr-3 font-bold">{log.action}</td>
                                        <td className="py-2 pr-3">
                                            {log.entityType} ({log.entityId.slice(0, 8)})
                                        </td>
                                        <td className="py-2 pr-3 text-(--muted)">{log.idempotencyKey}</td>
                                        <td className="py-2 text-(--muted)">{log.createdAt}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </div>
        </div>
    );
}

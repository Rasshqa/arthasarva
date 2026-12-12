import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { downloadAuthorizedBlob, formatIdr } from '../lib/api';
import type { ApprovalNotificationItem, PaymentBatchItem } from '../types/arthasarva';
import { PixelAlertIcon, PixelBellIcon, PixelCheckIcon, PixelDocIcon, PixelLockIcon } from './PixelIcons';

interface NotificationGateBannerProps {
    workspaceId: string;
    notifications: ApprovalNotificationItem[];
    paymentBatches: PaymentBatchItem[];
    verifyingId: string | null;
    onVerifyNotification: (
        notificationId: string,
        action: 'VERIFY_AND_EXECUTE' | 'REJECT',
        metadata?: { approverLabel?: string; decisionNote?: string },
    ) => Promise<void>;
}

function toVerifyHref(signedUrl: string): string {
    const idx = signedUrl.indexOf('/approvals/');
    return idx >= 0 ? signedUrl.slice(idx) : signedUrl;
}

export function NotificationGateBanner({
    workspaceId,
    notifications,
    paymentBatches,
    verifyingId,
    onVerifyNotification,
}: NotificationGateBannerProps) {
    const [copiedId, setCopiedId] = useState<string | null>(null);
    const [downloadingKey, setDownloadingKey] = useState<string | null>(null);
    const [approverLabel, setApproverLabel] = useState('');
    const [decisionNote, setDecisionNote] = useState('');

    if (notifications.length === 0) {
        return null;
    }

    const latest = notifications[0];
    const batch = paymentBatches.find((b) => b.id === latest.paymentBatchId) ?? paymentBatches[0] ?? null;
    const isPending = latest.status === 'UNREAD_PENDING';
    const isExecuted = latest.status === 'VERIFIED_EXECUTED';

    const handleDownload = async (url: string, filename: string, key: string) => {
        setDownloadingKey(key);
        try {
            await downloadAuthorizedBlob(url, workspaceId, filename);
        } finally {
            setDownloadingKey(null);
        }
    };

    const handleCopySignedLink = async (url: string, id: string) => {
        try {
            const absolute = url.startsWith('http') ? url : `${window.location.origin}${url}`;
            await navigator.clipboard.writeText(absolute);
            setCopiedId(id);
            window.setTimeout(() => setCopiedId(null), 2000);
        } catch {
            // Fallback silently if clipboard permission unavailable
        }
    };

    return (
        <section
            aria-label="Gerbang Persetujuan Pembayaran 1-Klik"
            className="pixel-panel-strong flex flex-col gap-4 border-(--border-strong) p-5"
        >
            <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="flex items-start gap-3">
                    <span
                        className={`flex h-10 w-10 shrink-0 items-center justify-center border-2 ${
                            isPending ? 'pixel-tile-assets' : isExecuted ? 'pixel-tile-income' : 'pixel-tile-expenses'
                        }`}
                    >
                        <PixelBellIcon className="h-5 w-5" />
                    </span>
                    <div className="flex flex-col gap-1">
                        <div className="flex flex-wrap items-center gap-2">
                            <span
                                className={`border px-2 py-0.5 font-mono text-[11px] font-bold ${
                                    isPending
                                        ? 'pixel-tile-assets'
                                        : isExecuted
                                          ? 'pixel-tile-income'
                                          : 'pixel-tile-expenses'
                                }`}
                            >
                                {isPending
                                    ? 'NOTIFIKASI GERBANG HITL: MENUNGGU VERIFIKASI 1-KLIK'
                                    : isExecuted
                                      ? 'TEREKSEKUSI PERMANEN'
                                      : 'BATCH DITOLAK AKUNTAN'}
                            </span>
                            {batch && (
                                <span className="font-mono text-xs text-(--muted)">
                                    Batch {batch.batchCode} | SHA-256 {batch.bundleSha256.slice(0, 12)}...
                                </span>
                            )}
                        </div>
                        <h2 className="font-display text-lg font-bold text-(--ink)">{latest.title}</h2>
                        <p className="max-w-3xl text-sm leading-relaxed text-(--muted)">{latest.summaryText}</p>
                    </div>
                </div>
            </div>

            {/* Transaction & Liquidity Impact Strip */}
            {batch && (
                <div className="grid grid-cols-1 gap-3 border-y-2 border-(--border-subtle) py-3 sm:grid-cols-3">
                    <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2">
                        <div className="font-mono text-[11px] text-(--muted)">SALDO KAS SEBELUMNYA</div>
                        <div className="tabular-idr font-mono text-base font-bold text-(--ink)">
                            {formatIdr(batch.preBalanceIdr)}
                        </div>
                    </div>
                    <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2">
                        <div className="font-mono text-[11px] text-(--muted)">TOTAL PEMBAYARAN & PAJAK</div>
                        <div className="tabular-idr font-mono text-base font-bold text-(--expenses)">
                            -{formatIdr(batch.totalAmountIdr)}
                        </div>
                    </div>
                    <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2">
                        <div className="font-mono text-[11px] text-(--muted)">
                            ESTIMASI SISA SALDO ({batch.liquidityStatus})
                        </div>
                        <div className="tabular-idr font-mono text-base font-bold text-(--income)">
                            {formatIdr(batch.postBalanceIdr)}
                        </div>
                    </div>
                </div>
            )}

            {/* Prepared Payment Artifacts + 1-Click Actions */}
            <div className="flex flex-wrap items-center justify-between gap-3">
                {batch && (
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="font-mono text-xs font-bold text-(--muted)">Berkas Siap Bayar:</span>
                        <button
                            type="button"
                            disabled={downloadingKey === 'csv'}
                            onClick={() =>
                                handleDownload(batch.downloadUrls.csv, `${batch.batchCode}-transfers.csv`, 'csv')
                            }
                            className="pixel-btn pixel-btn-secondary px-2.5 py-1.5 text-xs"
                        >
                            <PixelDocIcon className="h-3.5 w-3.5" />
                            Bank CSV
                        </button>
                        <button
                            type="button"
                            disabled={downloadingKey === 'xml'}
                            onClick={() =>
                                handleDownload(batch.downloadUrls.xml, `${batch.batchCode}-pain001.xml`, 'xml')
                            }
                            className="pixel-btn pixel-btn-secondary px-2.5 py-1.5 text-xs"
                        >
                            <PixelDocIcon className="h-3.5 w-3.5" />
                            ISO 20022 XML
                        </button>
                        <button
                            type="button"
                            disabled={downloadingKey === 'tax'}
                            onClick={() =>
                                handleDownload(batch.downloadUrls.taxJson, `${batch.batchCode}-ebilling.json`, 'tax')
                            }
                            className="pixel-btn pixel-btn-secondary px-2.5 py-1.5 text-xs"
                        >
                            <PixelDocIcon className="h-3.5 w-3.5" />
                            DJP e-Billing JSON
                        </button>
                    </div>
                )}

                {isPending ? (
                    <div className="flex w-full flex-col gap-3 border-t-2 border-(--border-subtle) pt-3">
                        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                            <div className="flex flex-col gap-1">
                                <label
                                    htmlFor={`banner-approver-${latest.id}`}
                                    className="font-mono text-[11px] font-bold text-(--muted)"
                                >
                                    Nama / Jabatan Penyetuju (Opsional)
                                </label>
                                <input
                                    id={`banner-approver-${latest.id}`}
                                    type="text"
                                    maxLength={255}
                                    value={approverLabel}
                                    onChange={(e) => setApproverLabel(e.target.value)}
                                    placeholder="Budi Santoso - Direktur Keuangan"
                                    disabled={verifyingId === latest.id}
                                    className="min-h-[44px] w-full border-2 border-(--border-ui) bg-(--bg) px-3 py-1.5 text-xs text-(--ink)"
                                />
                            </div>
                            <div className="flex flex-col gap-1">
                                <label
                                    htmlFor={`banner-note-${latest.id}`}
                                    className="font-mono text-[11px] font-bold text-(--muted)"
                                >
                                    Catatan Audit (Opsional)
                                </label>
                                <input
                                    id={`banner-note-${latest.id}`}
                                    type="text"
                                    maxLength={500}
                                    value={decisionNote}
                                    onChange={(e) => setDecisionNote(e.target.value)}
                                    placeholder="Sesuai PO dan e-Billing"
                                    disabled={verifyingId === latest.id}
                                    className="min-h-[44px] w-full border-2 border-(--border-ui) bg-(--bg) px-3 py-1.5 text-xs text-(--ink)"
                                />
                            </div>
                        </div>

                        <div className="flex flex-wrap items-center justify-end gap-2">
                            <Link
                                href={toVerifyHref(latest.signedVerifyUrl)}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                            >
                                Buka Halaman Verifikasi
                            </Link>
                            <button
                                type="button"
                                onClick={() => handleCopySignedLink(latest.signedVerifyUrl, latest.id)}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                            >
                                {copiedId === latest.id ? 'Tautan Tersalin' : 'Salin Tautan 1-Klik'}
                            </button>
                            <button
                                type="button"
                                disabled={verifyingId === latest.id}
                                onClick={() =>
                                    onVerifyNotification(latest.id, 'REJECT', {
                                        approverLabel,
                                        decisionNote,
                                    })
                                }
                                className="pixel-btn pixel-btn-expenses px-3 py-2 text-xs"
                            >
                                Tolak Batch
                            </button>
                            <button
                                type="button"
                                disabled={verifyingId === latest.id || batch?.liquidityStatus === 'SHORTFALL'}
                                onClick={() =>
                                    onVerifyNotification(latest.id, 'VERIFY_AND_EXECUTE', {
                                        approverLabel,
                                        decisionNote,
                                    })
                                }
                                className="pixel-btn pixel-btn-income"
                            >
                                <PixelCheckIcon className="h-4 w-4" />
                                {verifyingId === latest.id
                                    ? 'Mengeksekusi Permanen...'
                                    : 'Verifikasi & Eksekusi Permanen (1-Klik)'}
                            </button>
                        </div>
                    </div>
                ) : (
                    <div className="flex flex-wrap items-center gap-2 font-mono text-xs text-(--ink)">
                        {batch?.externalBankRef && (
                            <span className="pixel-tile-income flex items-center gap-1.5 border px-3 py-1 font-bold">
                                <PixelLockIcon className="h-3.5 w-3.5" />
                                Ref Bank: {batch.externalBankRef}
                            </span>
                        )}
                        {latest.approverLabel && (
                            <span className="border border-(--border-ui) bg-(--surface) px-2.5 py-1 text-[11px] text-(--ink)">
                                Penyetuju: {latest.approverLabel}
                            </span>
                        )}
                        {latest.decisionChannel && (
                            <span className="border border-(--border-ui) bg-(--surface) px-2.5 py-1 text-[11px] text-(--muted)">
                                Kanal: {latest.decisionChannel}
                            </span>
                        )}
                        <Link
                            href={toVerifyHref(latest.signedVerifyUrl)}
                            className="pixel-btn pixel-btn-secondary px-3 py-1.5 text-xs"
                        >
                            Lihat Resi Verifikasi
                        </Link>
                    </div>
                )}
            </div>

            {isPending && batch?.liquidityStatus === 'SHORTFALL' && (
                <div className="pixel-tile-expenses flex items-center gap-2 border px-3 py-2 font-mono text-xs font-bold">
                    <PixelAlertIcon className="h-4 w-4 shrink-0" />
                    Saldo kas/bank tidak mencukupi untuk batch ini. Tolak batch atau tambah saldo kas terlebih dahulu.
                </div>
            )}
        </section>
    );
}

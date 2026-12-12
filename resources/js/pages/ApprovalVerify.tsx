import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { PixelAlertIcon, PixelBellIcon, PixelCheckIcon, PixelDocIcon, PixelLockIcon } from '../components/PixelIcons';
import { formatIdr, getSavedTheme, saveTheme } from '../lib/api';
import type {
    ApprovalNotificationItem,
    ApprovalVerifyLinkState,
    FinancialObligationItem,
    LiquidityStatus,
    PaymentBatchStatus,
    ThemeMode,
} from '../types/arthasarva';

interface ApprovalVerifyBatch {
    id: string;
    batchCode: string;
    preBalanceIdr: number;
    totalAmountIdr: number;
    postBalanceIdr: number;
    liquidityStatus: LiquidityStatus;
    obligationCount: number;
    bundleSha256: string;
    status: PaymentBatchStatus;
    externalBankRef: string | null;
    postedJournalEntryId: string | null;
    executedAt: string | null;
    createdAt: string | null;
}

interface ApprovalVerifyProps {
    linkState: ApprovalVerifyLinkState;
    checksumValid?: boolean;
    verifyPostUrl?: string;
    notification?: Omit<ApprovalNotificationItem, 'signedVerifyUrl'> | null;
    batch?: ApprovalVerifyBatch | null;
    obligations?: FinancialObligationItem[];
    taxNtpnRefs?: Array<[string, string]>;
    downloadUrls?: {
        csv: string;
        xml: string;
        taxJson: string;
    };
}

interface VerifyFormPayload {
    action: 'VERIFY_AND_EXECUTE' | 'REJECT';
    approverLabel: string;
    decisionNote: string;
    reason: string;
}

function linkErrorCopy(linkState: ApprovalVerifyLinkState): { title: string; body: string; badge: string } {
    switch (linkState) {
        case 'EXPIRED':
            return {
                badge: 'TAUTAN KEDALUWARSA (403)',
                title: 'Tautan Verifikasi 1-Klik Telah Kedaluwarsa',
                body: 'Tautan verifikasi sementara hanya berlaku selama 24 jam demi keamanan otorisasi. Silakan buka notifikasi terbaru langsung melalui workbench ArthaSarva.',
            };
        case 'INVALID_SIGNATURE':
            return {
                badge: 'TANDA TANGAN TIDAK VALID (403)',
                title: 'Tautan Verifikasi Tidak Sah atau Telah Diubah',
                body: 'Tanda tangan kriptografi pada URL ini tidak valid. Jangan lanjutkan transaksi dari tautan ini dan buka notifikasi resmi di workbench ArthaSarva.',
            };
        default:
            return {
                badge: 'DATA TIDAK DITEMUKAN (404)',
                title: 'Notifikasi Persetujuan Tidak Ditemukan',
                body: 'Notifikasi atau batch pembayaran yang diminta sudah tidak tersedia pada workspace ini.',
            };
    }
}

export default function ApprovalVerify({
    linkState,
    checksumValid = true,
    verifyPostUrl,
    notification = null,
    batch = null,
    obligations = [],
    taxNtpnRefs = [],
    downloadUrls,
}: ApprovalVerifyProps) {
    const [theme, setTheme] = useState<ThemeMode>(() => getSavedTheme());
    const { flash, url: currentInertiaUrl } = usePage();
    const toastMessage = typeof flash?.toast === 'string' ? flash.toast : null;
    const errorFlash = typeof flash?.error === 'string' ? flash.error : null;

    const form = useForm<VerifyFormPayload>({
        action: 'VERIFY_AND_EXECUTE',
        approverLabel: notification?.approverLabel ?? '',
        decisionNote: notification?.decisionNote ?? '',
        reason: '',
    });

    useEffect(() => {
        saveTheme(theme);
    }, [theme]);

    const postTarget = verifyPostUrl || currentInertiaUrl;

    const handleDecision = (action: 'VERIFY_AND_EXECUTE' | 'REJECT') => {
        form.transform((current) => ({
            ...current,
            action,
            reason: action === 'REJECT' ? current.decisionNote : '',
        }));
        form.post(postTarget, {
            preserveScroll: true,
        });
    };

    const isInvalidLink = linkState !== 'VALID' || !notification || !batch;

    if (isInvalidLink) {
        const copy = linkErrorCopy(linkState);
        return (
            <>
                <Head title={`${copy.title} | ArthaSarva`} />
                <div className="flex min-h-dvh flex-col bg-(--bg) text-(--ink)">
                    <header className="border-b-2 border-(--border-ui) bg-(--surface)">
                        <div className="mx-auto flex max-w-4xl items-center justify-between gap-3 px-4 py-3 sm:px-6">
                            <div className="flex items-center gap-3">
                                <span className="pixel-tile-assets flex h-10 w-10 shrink-0 items-center justify-center border-2 font-pixel text-base font-bold">
                                    AS
                                </span>
                                <span className="font-display text-base font-bold">ArthaSarva</span>
                            </div>
                            <button
                                type="button"
                                onClick={() => setTheme((t) => (t === 'dark' ? 'light' : 'dark'))}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                            >
                                Tema: {theme === 'dark' ? 'Grafit' : 'Kertas'}
                            </button>
                        </div>
                    </header>

                    <main className="mx-auto flex w-full max-w-2xl flex-1 items-center px-4 py-10 sm:px-6">
                        <section role="alert" className="pixel-panel-strong flex w-full flex-col gap-4 p-6">
                            <div className="flex items-center gap-2">
                                <span className="pixel-tile-expenses inline-flex items-center gap-1.5 border px-2.5 py-1 font-mono text-xs font-bold">
                                    <PixelAlertIcon className="h-4 w-4" />
                                    {copy.badge}
                                </span>
                            </div>
                            <h1 className="font-display text-xl font-bold text-(--ink) sm:text-2xl">{copy.title}</h1>
                            <p className="text-sm leading-relaxed text-(--muted)">{copy.body}</p>
                            <div className="pt-2">
                                <Link href="/" className="pixel-btn pixel-btn-primary">
                                    Buka Workbench ArthaSarva
                                </Link>
                            </div>
                        </section>
                    </main>
                </div>
            </>
        );
    }

    const isPending = notification.status === 'UNREAD_PENDING' && batch.status === 'PENDING_APPROVAL';
    const isExecuting = batch.status === 'EXECUTING';
    const isExecuted = notification.status === 'VERIFIED_EXECUTED' || batch.status === 'EXECUTED';
    const isRejected = notification.status === 'REJECTED' || batch.status === 'REJECTED';
    const canSubmit = isPending && checksumValid && batch.liquidityStatus !== 'SHORTFALL' && !form.processing;

    return (
        <>
            <Head title={`Verifikasi Batch ${batch.batchCode} | ArthaSarva`} />

            <div className="min-h-dvh bg-(--bg) text-(--ink)">
                <header className="sticky top-0 z-20 border-b-2 border-(--border-ui) bg-(--bg)/95">
                    <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
                        <div className="flex min-w-0 items-center gap-3">
                            <span
                                aria-hidden="true"
                                className="pixel-tile-assets flex h-10 w-10 shrink-0 items-center justify-center border-2 font-pixel text-base font-bold shadow-[3px_3px_0_var(--shadow-hard)]"
                            >
                                AS
                            </span>
                            <div className="min-w-0">
                                <div className="font-display text-base font-bold text-(--ink)">
                                    ArthaSarva HITL Gate
                                </div>
                                <div className="font-mono text-[11px] text-(--muted)">
                                    Otorisasi 1-Klik Batch {batch.batchCode}
                                </div>
                            </div>
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                            <button
                                type="button"
                                onClick={() => setTheme((t) => (t === 'dark' ? 'light' : 'dark'))}
                                className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                            >
                                Tema: {theme === 'dark' ? 'Grafit' : 'Kertas'}
                            </button>
                            <Link href="/" className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs">
                                Buka Workbench
                            </Link>
                        </div>
                    </div>
                </header>

                <main className="mx-auto flex max-w-5xl flex-col gap-5 px-4 py-6 sm:px-6">
                    {(toastMessage || errorFlash) && (
                        <div
                            role={errorFlash ? 'alert' : 'status'}
                            className={`pixel-panel-strong flex items-center gap-2 border-2 px-4 py-3 font-mono text-xs font-semibold ${
                                errorFlash ? 'pixel-tile-expenses' : 'pixel-tile-income'
                            }`}
                        >
                            <PixelAlertIcon className="h-4 w-4 shrink-0" />
                            <span>{errorFlash ?? toastMessage}</span>
                        </div>
                    )}

                    {!checksumValid && (
                        <div
                            role="alert"
                            className="pixel-panel-strong pixel-tile-expenses flex flex-col gap-2 border-2 p-4"
                        >
                            <div className="flex items-center gap-2 font-mono text-xs font-bold">
                                <PixelAlertIcon className="h-4 w-4 shrink-0" />
                                PERINGATAN KEAMANAN: BUNDLE_CHECKSUM_MISMATCH
                            </div>
                            <p className="text-sm font-medium">
                                Checksum SHA-256 berkas pembayaran berubah sejak tahap persiapan. Eksekusi permanen
                                dikunci demi menjaga integritas audit.
                            </p>
                        </div>
                    )}

                    {/* Main Confirmation / Receipt Card */}
                    <section className="pixel-panel-strong flex flex-col gap-5 p-5">
                        <div className="flex flex-wrap items-start justify-between gap-3">
                            <div className="flex items-start gap-3">
                                <span
                                    className={`flex h-11 w-11 shrink-0 items-center justify-center border-2 ${
                                        isExecuted
                                            ? 'pixel-tile-income'
                                            : isRejected
                                              ? 'pixel-tile-expenses'
                                              : 'pixel-tile-assets'
                                    }`}
                                >
                                    {isExecuted ? (
                                        <PixelLockIcon className="h-5 w-5" />
                                    ) : (
                                        <PixelBellIcon className="h-5 w-5" />
                                    )}
                                </span>
                                <div className="flex flex-col gap-1.5">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span
                                            className={`border px-2 py-0.5 font-mono text-[11px] font-bold ${
                                                isExecuted
                                                    ? 'pixel-tile-income'
                                                    : isRejected
                                                      ? 'pixel-tile-expenses'
                                                      : 'pixel-tile-assets'
                                            }`}
                                        >
                                            {isPending
                                                ? 'MENUNGGU KONFIRMASI POST'
                                                : isExecuting
                                                  ? 'SEDANG DIEKSEKUSI'
                                                  : isExecuted
                                                    ? 'RESI PERMANEN: TEREKSEKUSI'
                                                    : 'RESI PERMANEN: DITOLAK'}
                                        </span>
                                        <span className="font-mono text-xs text-(--muted)">
                                            Batch {batch.batchCode}
                                        </span>
                                    </div>
                                    <h1 className="font-display text-xl font-bold text-(--ink) sm:text-2xl">
                                        {notification.title}
                                    </h1>
                                    <p className="max-w-3xl text-sm leading-relaxed text-(--muted)">
                                        {notification.summaryText}
                                    </p>
                                </div>
                            </div>
                        </div>

                        {/* Cash Impact Strip */}
                        <div className="grid grid-cols-1 gap-3 border-y-2 border-(--border-subtle) py-4 sm:grid-cols-3">
                            <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2.5">
                                <div className="font-mono text-[11px] text-(--muted)">SALDO KAS SEBELUMNYA</div>
                                <div className="tabular-idr mt-0.5 font-mono text-base font-bold text-(--ink)">
                                    {formatIdr(batch.preBalanceIdr)}
                                </div>
                            </div>
                            <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2.5">
                                <div className="font-mono text-[11px] text-(--muted)">TOTAL PEMBAYARAN & PAJAK</div>
                                <div className="tabular-idr mt-0.5 font-mono text-base font-bold text-(--expenses)">
                                    -{formatIdr(batch.totalAmountIdr)}
                                </div>
                            </div>
                            <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2.5">
                                <div className="font-mono text-[11px] text-(--muted)">
                                    ESTIMASI SISA SALDO ({batch.liquidityStatus})
                                </div>
                                <div className="tabular-idr mt-0.5 font-mono text-base font-bold text-(--income)">
                                    {formatIdr(batch.postBalanceIdr)}
                                </div>
                            </div>
                        </div>

                        {/* SHA-256 Digest & Signed Artifact Downloads */}
                        <div className="flex flex-col gap-3 border-b-2 border-(--border-subtle) pb-4">
                            <div className="flex flex-wrap items-center gap-2 font-mono text-xs">
                                <span className="font-bold text-(--muted)">SHA-256 Bundle:</span>
                                <code className="border border-(--border-ui) bg-(--bg) px-2 py-0.5 text-[11px] break-all text-(--ink)">
                                    {batch.bundleSha256}
                                </code>
                            </div>

                            {downloadUrls && (
                                <div className="flex flex-wrap items-center gap-2">
                                    <span className="font-mono text-xs font-bold text-(--muted)">
                                        Unduh Berkas Audit:
                                    </span>
                                    <a
                                        href={downloadUrls.csv}
                                        download={`${batch.batchCode}-transfers.csv`}
                                        className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                                    >
                                        <PixelDocIcon className="h-3.5 w-3.5" />
                                        Bank CSV
                                    </a>
                                    <a
                                        href={downloadUrls.xml}
                                        download={`${batch.batchCode}-pain001.xml`}
                                        className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                                    >
                                        <PixelDocIcon className="h-3.5 w-3.5" />
                                        ISO 20022 XML
                                    </a>
                                    <a
                                        href={downloadUrls.taxJson}
                                        download={`${batch.batchCode}-ebilling.json`}
                                        className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs"
                                    >
                                        <PixelDocIcon className="h-3.5 w-3.5" />
                                        DJP e-Billing JSON
                                    </a>
                                </div>
                            )}
                        </div>

                        {/* Obligation Lines (Empty / Responsive Mobile Cards / Desktop Table) */}
                        <div className="flex flex-col gap-3">
                            <div className="flex items-center justify-between gap-2">
                                <h2 className="font-display text-base font-bold text-(--ink)">
                                    Rincian Kewajiban Batch ({obligations.length})
                                </h2>
                            </div>

                            {obligations.length === 0 ? (
                                <div className="border-2 border-(--border-ui) bg-(--bg) p-4 font-mono text-xs text-(--muted)">
                                    Belum ada rincian kewajiban pada batch ini.
                                </div>
                            ) : (
                                <>
                                    <div className="hidden overflow-x-auto border-2 border-(--border-ui) md:block">
                                        <table className="w-full border-collapse text-left text-xs">
                                            <thead className="border-b-2 border-(--border-ui) bg-(--surface) font-mono text-[11px] text-(--muted)">
                                                <tr>
                                                    <th className="px-3 py-2">Lawan Transaksi</th>
                                                    <th className="px-3 py-2">Sumber</th>
                                                    <th className="px-3 py-2">Referensi / Billing</th>
                                                    <th className="px-3 py-2">Jatuh Tempo</th>
                                                    <th className="px-3 py-2 text-right">Nominal IDR</th>
                                                    <th className="px-3 py-2">Status</th>
                                                </tr>
                                            </thead>
                                            <tbody className="divide-y divide-(--border-subtle) bg-(--bg)">
                                                {obligations.map((ob) => (
                                                    <tr key={ob.id}>
                                                        <td className="px-3 py-2.5 font-medium text-(--ink)">
                                                            {ob.counterpartyName}
                                                        </td>
                                                        <td className="px-3 py-2.5 font-mono text-[11px] text-(--muted)">
                                                            {ob.sourceSystem}
                                                        </td>
                                                        <td className="px-3 py-2.5 font-mono text-[11px] text-(--ink)">
                                                            {ob.billingCode ?? ob.externalRef}
                                                        </td>
                                                        <td className="px-3 py-2.5 font-mono text-[11px] text-(--muted)">
                                                            {ob.dueDate}
                                                        </td>
                                                        <td className="tabular-idr px-3 py-2.5 text-right font-mono font-bold text-(--ink)">
                                                            {formatIdr(ob.amountIdr)}
                                                        </td>
                                                        <td className="px-3 py-2.5 font-mono text-[11px] text-(--muted)">
                                                            {ob.settlementRef ?? ob.executionStatus}
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>

                                    <div className="flex flex-col gap-2.5 md:hidden">
                                        {obligations.map((ob) => (
                                            <div
                                                key={ob.id}
                                                className="flex flex-col gap-1.5 border-2 border-(--border-ui) bg-(--bg) p-3 text-xs"
                                            >
                                                <div className="flex items-start justify-between gap-2">
                                                    <span className="font-semibold text-(--ink)">
                                                        {ob.counterpartyName}
                                                    </span>
                                                    <span className="tabular-idr shrink-0 font-mono font-bold text-(--ink)">
                                                        {formatIdr(ob.amountIdr)}
                                                    </span>
                                                </div>
                                                <div className="flex flex-wrap gap-x-3 gap-y-1 font-mono text-[11px] text-(--muted)">
                                                    <span>{ob.sourceSystem}</span>
                                                    <span>{ob.billingCode ?? ob.externalRef}</span>
                                                    <span>Tempo: {ob.dueDate}</span>
                                                </div>
                                            </div>
                                        ))}
                                    </div>
                                </>
                            )}
                        </div>

                        {/* Interactive 1-Click Form OR Read-Only Receipt */}
                        {isPending ? (
                            <form
                                onSubmit={(e) => {
                                    e.preventDefault();
                                    handleDecision('VERIFY_AND_EXECUTE');
                                }}
                                className="flex flex-col gap-4 border-t-2 border-(--border-subtle) pt-4"
                            >
                                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                                    <div className="flex flex-col gap-1.5">
                                        <label
                                            htmlFor="approver-label"
                                            className="font-mono text-xs font-bold text-(--ink)"
                                        >
                                            Nama / Jabatan Penyetuju (Opsional)
                                        </label>
                                        <input
                                            id="approver-label"
                                            type="text"
                                            maxLength={255}
                                            value={form.data.approverLabel}
                                            onChange={(e) => form.setData('approverLabel', e.target.value)}
                                            placeholder="Contoh: Budi Santoso - Direktur Keuangan"
                                            disabled={form.processing}
                                            className="min-h-[44px] w-full border-2 border-(--border-ui) bg-(--bg) px-3 py-2 text-sm text-(--ink)"
                                        />
                                    </div>
                                    <div className="flex flex-col gap-1.5">
                                        <label
                                            htmlFor="decision-note"
                                            className="font-mono text-xs font-bold text-(--ink)"
                                        >
                                            Catatan Audit (Opsional)
                                        </label>
                                        <input
                                            id="decision-note"
                                            type="text"
                                            maxLength={500}
                                            value={form.data.decisionNote}
                                            onChange={(e) => form.setData('decisionNote', e.target.value)}
                                            placeholder="Contoh: Disetujui sesuai faktur dan e-Billing"
                                            disabled={form.processing}
                                            className="min-h-[44px] w-full border-2 border-(--border-ui) bg-(--bg) px-3 py-2 text-sm text-(--ink)"
                                        />
                                    </div>
                                </div>

                                {batch.liquidityStatus === 'SHORTFALL' && (
                                    <div className="pixel-tile-expenses flex items-center gap-2 border px-3 py-2 font-mono text-xs font-bold">
                                        <PixelAlertIcon className="h-4 w-4 shrink-0" />
                                        Saldo kas/bank tidak mencukupi untuk batch ini. Tolak batch atau tambah saldo
                                        kas terlebih dahulu.
                                    </div>
                                )}

                                <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-end">
                                    <button
                                        type="button"
                                        disabled={!checksumValid || form.processing}
                                        onClick={() => handleDecision('REJECT')}
                                        className="pixel-btn pixel-btn-expenses w-full sm:w-auto"
                                    >
                                        {form.processing && form.data.action === 'REJECT'
                                            ? 'Memproses Penolakan...'
                                            : 'Tolak Batch'}
                                    </button>
                                    <button
                                        type="submit"
                                        disabled={!canSubmit}
                                        className="pixel-btn pixel-btn-income w-full sm:w-auto"
                                    >
                                        <PixelCheckIcon className="h-4 w-4" />
                                        {form.processing && form.data.action === 'VERIFY_AND_EXECUTE'
                                            ? 'Mengeksekusi Permanen...'
                                            : 'Verifikasi & Eksekusi Permanen'}
                                    </button>
                                </div>
                            </form>
                        ) : isExecuting ? (
                            <div
                                role="status"
                                className="flex flex-wrap items-center justify-between gap-3 border-t-2 border-(--border-subtle) pt-4 font-mono text-xs"
                            >
                                <span>
                                    Batch pembayaran sedang dalam proses eksekusi oleh permintaan lain. Muat ulang untuk
                                    melihat resi terbaru.
                                </span>
                                <Link href={postTarget} className="pixel-btn pixel-btn-secondary px-3 py-2 text-xs">
                                    Muat Ulang Status
                                </Link>
                            </div>
                        ) : (
                            <div className="flex flex-col gap-4 border-t-2 border-(--border-subtle) pt-4">
                                <h2 className="font-display text-base font-bold text-(--ink)">
                                    Resi Audit Keputusan (Baca-Saja)
                                </h2>
                                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
                                    <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2">
                                        <div className="font-mono text-[11px] text-(--muted)">REFERENSI BANK</div>
                                        <div className="mt-0.5 font-mono text-xs font-bold break-all text-(--ink)">
                                            {batch.externalBankRef ?? '-'}
                                        </div>
                                    </div>
                                    <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2">
                                        <div className="font-mono text-[11px] text-(--muted)">PENYETUJU</div>
                                        <div className="mt-0.5 font-mono text-xs font-bold text-(--ink)">
                                            {notification.approverLabel ?? '-'}
                                        </div>
                                    </div>
                                    <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2">
                                        <div className="font-mono text-[11px] text-(--muted)">WAKTU KEPUTUSAN</div>
                                        <div className="mt-0.5 font-mono text-xs font-bold text-(--ink)">
                                            {notification.decidedAt ?? batch.executedAt ?? '-'}
                                        </div>
                                    </div>
                                    <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2">
                                        <div className="font-mono text-[11px] text-(--muted)">KANAL OTORISASI</div>
                                        <div className="mt-0.5 font-mono text-xs font-bold text-(--ink)">
                                            {notification.decisionChannel ?? '-'}
                                        </div>
                                    </div>
                                </div>

                                {notification.decisionNote && (
                                    <div className="border-2 border-(--border-ui) bg-(--bg) px-3 py-2 text-xs">
                                        <span className="font-mono font-bold text-(--muted)">Catatan Audit: </span>
                                        <span className="text-(--ink)">{notification.decisionNote}</span>
                                    </div>
                                )}

                                {taxNtpnRefs.length > 0 && (
                                    <div className="flex flex-col gap-1.5 border-2 border-(--border-ui) bg-(--bg) p-3">
                                        <div className="font-mono text-[11px] font-bold text-(--muted)">
                                            REFERENSI NTPN DJP ({taxNtpnRefs.length})
                                        </div>
                                        <div className="flex flex-wrap gap-2">
                                            {taxNtpnRefs.map(([extRef, ntpn]) => (
                                                <span
                                                    key={`${extRef}-${ntpn}`}
                                                    className="pixel-tile-income border px-2.5 py-1 font-mono text-xs font-bold"
                                                >
                                                    {extRef}: {ntpn}
                                                </span>
                                            ))}
                                        </div>
                                    </div>
                                )}

                                <div className="flex justify-end pt-1">
                                    <Link href="/" className="pixel-btn pixel-btn-primary">
                                        Kembali ke Workbench ArthaSarva
                                    </Link>
                                </div>
                            </div>
                        )}
                    </section>
                </main>
            </div>
        </>
    );
}

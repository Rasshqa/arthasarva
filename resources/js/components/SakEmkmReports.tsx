import { useEffect, useState } from 'react';

import { formatIdr } from '../lib/api';
import type {
    AuditLogItem,
    FinancialObligationItem,
    PaymentBatchItem,
    PeriodSummary,
    SakEmkmData,
} from '../types/arthasarva';
import { PixelCheckIcon, PixelLockIcon } from './PixelIcons';

interface SakEmkmReportsProps {
    period: PeriodSummary | null;
    report: SakEmkmData | null;
    auditLogs: AuditLogItem[];
    obligations?: FinancialObligationItem[];
    paymentBatches?: PaymentBatchItem[];
    loading: boolean;
    error: string | null;
    closing: boolean;
    onRetry: () => void;
    onJumpToApprovals?: () => void;
    onClosePeriod: (periodId: string) => Promise<void>;
}

function auditActionLabel(action: AuditLogItem['action']): string {
    switch (action) {
        case 'APPROVE_PROPOSAL':
            return 'Setujui Draft Jurnal';
        case 'EDIT_PROPOSAL':
            return 'Edit & Setujui Draft';
        case 'REJECT_PROPOSAL':
            return 'Tolak Draft Jurnal';
        case 'EXECUTE_SETTLEMENT':
            return 'Eksekusi Pembayaran & Pajak 1-Klik';
        case 'REJECT_SETTLEMENT':
            return 'Tolak Batch Pembayaran';
        case 'CLOSE_PERIOD':
            return 'Kunci Tutup Buku Periode';
        default:
            return action;
    }
}

export function SakEmkmReports({
    period,
    report,
    auditLogs,
    obligations = [],
    paymentBatches = [],
    loading,
    error,
    closing,
    onRetry,
    onJumpToApprovals,
    onClosePeriod,
}: SakEmkmReportsProps) {
    const [showCloseModal, setShowCloseModal] = useState(false);
    const [confirmedCheck, setConfirmedCheck] = useState(false);

    useEffect(() => {
        if (!showCloseModal) {
            return;
        }
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setShowCloseModal(false);
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [showCloseModal]);

    if (loading) {
        return (
            <div className="pixel-panel p-6 font-mono text-sm text-(--muted)">
                Menghitung Laporan Laba Rugi, Neraca, dan CALK Ringkas SAK EMKM...
            </div>
        );
    }

    if (error) {
        return (
            <div className="pixel-panel-strong flex flex-col gap-3 p-6">
                <p className="font-mono text-sm font-bold text-(--ink)">Gagal Memuat Laporan SAK EMKM</p>
                <p className="text-sm text-(--muted)">{error}</p>
                <div>
                    <button type="button" onClick={onRetry} className="pixel-btn pixel-btn-primary">
                        Coba Muat Ulang
                    </button>
                </div>
            </div>
        );
    }

    if (!report || !period) {
        return (
            <div className="pixel-panel p-6">
                <p className="text-sm text-(--muted)">
                    Data laporan periode belum tersedia. Muat demo UMKM terlebih dahulu.
                </p>
            </div>
        );
    }

    const canClose = period.status !== 'CLOSED' && period.pendingProposalsCount === 0 && report.isBalanced;

    return (
        <div className="flex flex-col gap-6">
            {/* Period Close Readiness Gate #2 */}
            <div className="pixel-panel-strong flex flex-col justify-between gap-4 p-5 md:flex-row md:items-center">
                <div className="flex flex-col gap-2">
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="pixel-tile-savings border-2 px-2.5 py-0.5 font-mono text-xs font-bold">
                            PERIODE {period.periodCode}
                        </span>
                        <span
                            className={`border px-2.5 py-0.5 font-mono text-xs font-bold ${
                                period.status === 'CLOSED' ? 'pixel-tile-assets' : 'pixel-tile-income'
                            }`}
                        >
                            STATUS: {period.status}
                        </span>
                        <span
                            className={`border px-2.5 py-0.5 font-mono text-xs font-bold ${
                                report.isBalanced ? 'pixel-tile-income' : 'pixel-tile-expenses'
                            }`}
                        >
                            {report.isBalanced ? 'NERACA SEIMBANG' : 'NERACA BELUM SEIMBANG'}
                        </span>
                    </div>
                    <p className="text-sm text-(--muted)">
                        {period.status === 'CLOSED'
                            ? `Periode telah dikunci secara permanen pada ${period.closedAt ?? '-'}.`
                            : period.pendingProposalsCount > 0
                              ? `Tutup buku ditahan: selesaikan ${period.pendingProposalsCount} proposal tertunda di Antrean HITL terlebih dahulu.`
                              : 'Semua proposal telah diputuskan dan Neraca seimbang. Siap untuk penguncian Tutup Buku.'}
                    </p>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                    {period.status !== 'CLOSED' && period.pendingProposalsCount > 0 && onJumpToApprovals && (
                        <button
                            type="button"
                            onClick={onJumpToApprovals}
                            className="pixel-btn pixel-btn-assets text-xs"
                        >
                            Periksa {period.pendingProposalsCount} Draft Tertunda
                        </button>
                    )}
                    <button
                        type="button"
                        disabled={!canClose || closing}
                        onClick={() => {
                            setConfirmedCheck(false);
                            setShowCloseModal(true);
                        }}
                        className="pixel-btn pixel-btn-primary"
                    >
                        <PixelLockIcon className="h-4 w-4" />
                        {period.status === 'CLOSED' ? 'Periode Terkunci (CLOSED)' : 'Tutup Buku Periode'}
                    </button>
                </div>
            </div>

            {/* Accounting Equation Proof Banner */}
            <div className="pixel-panel flex flex-wrap items-center justify-between gap-3 px-5 py-3">
                <span className="font-mono text-xs font-bold text-(--ink)">
                    PERSAMAAN DASAR AKUNTANSI: ASET ({formatIdr(report.balanceSheet.totalAssetsIdr)}) == LIABILITAS +
                    EKUITAS ({formatIdr(report.balanceSheet.totalLiabilitiesAndEquityIdr)})
                </span>
                <span
                    className={`border-2 px-2.5 py-1 font-mono text-xs font-bold ${
                        report.isBalanced ? 'pixel-tile-income' : 'pixel-tile-expenses'
                    }`}
                >
                    {report.isBalanced ? 'SEIMBANG (0 SELISIH)' : 'SELISIH TERDETEKSI'}
                </span>
            </div>

            {/* 3 Official IAI SAK EMKM Components */}
            <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
                {/* 1. Laporan Laba Rugi */}
                <section className="pixel-panel min-w-0 p-5">
                    <h3 className="border-b-2 border-(--border-ui) pb-2 font-display text-base font-bold text-(--ink)">
                        1. LAPORAN LABA RUGI (SAK EMKM)
                    </h3>

                    <div className="mt-4 flex flex-col gap-4">
                        <div>
                            <div className="mb-1.5 inline-block pixel-tile-income border px-2 py-0.5 font-mono text-xs font-bold">
                                PENDAPATAN (INCOME)
                            </div>
                            {report.incomeStatement.revenues.length === 0 ? (
                                <p className="font-mono text-xs text-(--muted)">Belum ada pendapatan dibukukan.</p>
                            ) : (
                                report.incomeStatement.revenues.map((row) => (
                                    <div
                                        key={row.code}
                                        className="flex items-center justify-between border-b border-(--border-subtle) py-1.5 text-sm"
                                    >
                                        <span className="font-mono text-xs text-(--ink)">
                                            {row.code} {row.name}
                                        </span>
                                        <span className="tabular-idr font-semibold text-(--ink)">
                                            {formatIdr(row.balanceIdr)}
                                        </span>
                                    </div>
                                ))
                            )}
                        </div>

                        <div>
                            <div className="mb-1.5 inline-block pixel-tile-expenses border px-2 py-0.5 font-mono text-xs font-bold">
                                BEBAN USAHA (EXPENSES)
                            </div>
                            {report.incomeStatement.expenses.length === 0 ? (
                                <p className="font-mono text-xs text-(--muted)">Belum ada beban dibukukan.</p>
                            ) : (
                                report.incomeStatement.expenses.map((row) => (
                                    <div
                                        key={row.code}
                                        className="flex items-center justify-between border-b border-(--border-subtle) py-1.5 text-sm"
                                    >
                                        <span className="font-mono text-xs text-(--ink)">
                                            {row.code} {row.name}
                                        </span>
                                        <span className="tabular-idr font-semibold text-(--ink)">
                                            {formatIdr(row.balanceIdr)}
                                        </span>
                                    </div>
                                ))
                            )}
                        </div>

                        <div className="flex items-center justify-between border-t-2 border-b-4 border-double border-(--border-strong) py-2.5 font-mono text-sm font-bold text-(--ink)">
                            <span>LABA / RUGI BERSIH PERIODE</span>
                            <span className="tabular-idr">{formatIdr(report.incomeStatement.netIncomeIdr)}</span>
                        </div>
                    </div>
                </section>

                {/* 2. Laporan Posisi Keuangan (Neraca) */}
                <section className="pixel-panel min-w-0 p-5">
                    <h3 className="border-b-2 border-(--border-ui) pb-2 font-display text-base font-bold text-(--ink)">
                        2. LAPORAN POSISI KEUANGAN / NERACA
                    </h3>

                    <div className="mt-4 flex flex-col gap-4">
                        <div>
                            <div className="mb-1.5 inline-block pixel-tile-assets border px-2 py-0.5 font-mono text-xs font-bold">
                                ASET (ASSETS)
                            </div>
                            {report.balanceSheet.assets.map((row) => (
                                <div
                                    key={row.code}
                                    className="flex items-center justify-between border-b border-(--border-subtle) py-1.5 text-sm"
                                >
                                    <span className="font-mono text-xs text-(--ink)">
                                        {row.code} {row.name}
                                    </span>
                                    <span className="tabular-idr font-semibold text-(--ink)">
                                        {formatIdr(row.balanceIdr)}
                                    </span>
                                </div>
                            ))}
                            <div className="mt-2 flex items-center justify-between border-t-2 border-b-4 border-double border-(--border-strong) py-2 font-mono text-xs font-bold text-(--ink)">
                                <span>TOTAL ASET</span>
                                <span className="tabular-idr">{formatIdr(report.balanceSheet.totalAssetsIdr)}</span>
                            </div>
                        </div>

                        <div>
                            <div className="mb-1.5 inline-block pixel-tile-savings border px-2 py-0.5 font-mono text-xs font-bold">
                                LIABILITAS & EKUITAS (SAVINGS & MODAL)
                            </div>
                            {report.balanceSheet.liabilities.map((row) => (
                                <div
                                    key={row.code}
                                    className="flex items-center justify-between border-b border-(--border-subtle) py-1.5 text-sm"
                                >
                                    <span className="font-mono text-xs text-(--ink)">
                                        {row.code} {row.name}
                                    </span>
                                    <span className="tabular-idr font-semibold text-(--ink)">
                                        {formatIdr(row.balanceIdr)}
                                    </span>
                                </div>
                            ))}
                            {report.balanceSheet.equities.map((row) => (
                                <div
                                    key={row.code}
                                    className="flex items-center justify-between border-b border-(--border-subtle) py-1.5 text-sm"
                                >
                                    <span className="font-mono text-xs text-(--ink)">
                                        {row.code} {row.name}
                                    </span>
                                    <span className="tabular-idr font-semibold text-(--ink)">
                                        {formatIdr(row.balanceIdr)}
                                    </span>
                                </div>
                            ))}
                            <div className="flex items-center justify-between border-b border-(--border-subtle) py-1.5 text-sm">
                                <span className="font-mono text-xs text-(--ink)">Laba (Rugi) Periode Berjalan</span>
                                <span className="tabular-idr font-semibold text-(--ink)">
                                    {formatIdr(report.balanceSheet.currentPeriodNetIncomeIdr)}
                                </span>
                            </div>
                            <div className="mt-2 flex items-center justify-between border-t-2 border-b-4 border-double border-(--border-strong) py-2 font-mono text-xs font-bold text-(--ink)">
                                <span>TOTAL LIABILITAS + EKUITAS</span>
                                <span className="tabular-idr">
                                    {formatIdr(report.balanceSheet.totalLiabilitiesAndEquityIdr)}
                                </span>
                            </div>
                        </div>
                    </div>
                </section>
            </div>

            {/* 3. Catatan atas Laporan Keuangan (CALK Ringkas) */}
            <section className="pixel-panel p-5">
                <h3 className="border-b-2 border-(--border-ui) pb-2 font-display text-base font-bold text-(--ink)">
                    3. CATATAN ATAS LAPORAN KEUANGAN (CALK RINGKAS)
                </h3>
                <div className="mt-3 grid grid-cols-1 gap-2 font-mono text-xs text-(--muted) sm:grid-cols-3">
                    <div>STANDAR: {report.calkSummary.accountingStandard}</div>
                    <div>MATA UANG: {report.calkSummary.reportingCurrency}</div>
                    <div>ENTRI TERBUKU: {report.calkSummary.approvedEntriesCount} JURNAL</div>
                </div>
                <ul className="mt-4 flex flex-col gap-2 text-sm text-(--ink)">
                    {report.calkSummary.notes.map((note) => (
                        <li key={note} className="border-l-2 border-(--border-strong) pl-3 leading-relaxed">
                            {note}
                        </li>
                    ))}
                </ul>
            </section>

            {/* Posted General Ledger */}
            <section className="pixel-panel p-5">
                <h3 className="mb-3 border-b-2 border-(--border-ui) pb-2 font-display text-base font-bold text-(--ink)">
                    BUKU BESAR TERBUKU (JURNAL UMUM FINAL)
                </h3>
                <div className="overflow-x-auto">
                    <table className="w-full min-w-[540px] border-collapse text-left text-sm">
                        <thead>
                            <tr className="border-b border-(--border-ui) font-mono text-xs text-(--muted)">
                                <th className="py-2 pr-3">TANGGAL</th>
                                <th className="py-2 pr-3">KETERANGAN / MEMO</th>
                                <th className="py-2 pr-3 text-right">DEBIT (IDR)</th>
                                <th className="py-2 text-right">KREDIT (IDR)</th>
                            </tr>
                        </thead>
                        <tbody>
                            {report.journalEntries.map((entry) => (
                                <tr key={entry.id} className="border-b border-(--border-subtle)">
                                    <td className="py-2 pr-3 font-mono text-xs text-(--muted)">{entry.entryDate}</td>
                                    <td className="py-2 pr-3 text-(--ink)">{entry.memo}</td>
                                    <td className="tabular-idr py-2 pr-3 text-right font-semibold text-(--ink)">
                                        {formatIdr(entry.totalDebitIdr)}
                                    </td>
                                    <td className="tabular-idr py-2 text-right font-semibold text-(--ink)">
                                        {formatIdr(entry.totalCreditIdr)}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            </section>

            {/* Settled Finance & Tax Execution Proof (NTPN / Bank Ref) */}
            {paymentBatches.some((b) => b.status === 'EXECUTED') && (
                <section className="pixel-panel p-5">
                    <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-b-2 border-(--border-ui) pb-2">
                        <h3 className="font-display text-base font-bold text-(--ink)">
                            BUKTI EKSEKUSI KEUANGAN & PAJAK PERMANEN (NTPN / BANK REF)
                        </h3>
                        <span className="pixel-tile-income border px-2 py-0.5 font-mono text-xs font-bold">
                            TERKONFIRMASI
                        </span>
                    </div>
                    <div className="overflow-x-auto">
                        <table className="w-full min-w-[540px] border-collapse text-left font-mono text-xs">
                            <thead>
                                <tr className="border-b border-(--border-ui) text-(--muted)">
                                    <th className="py-2 pr-3">REFERENSI</th>
                                    <th className="py-2 pr-3">PIHAK / JENIS</th>
                                    <th className="py-2 pr-3">KODE BILLING</th>
                                    <th className="py-2 pr-3">NTPN / REF BANK</th>
                                    <th className="py-2 text-right">NOMINAL (IDR)</th>
                                </tr>
                            </thead>
                            <tbody>
                                {obligations
                                    .filter((o) => o.executionStatus === 'SETTLED')
                                    .map((ob) => (
                                        <tr key={ob.id} className="border-b border-(--border-subtle) text-(--ink)">
                                            <td className="py-2 pr-3 font-bold">{ob.externalRef}</td>
                                            <td className="py-2 pr-3">{ob.counterpartyName}</td>
                                            <td className="py-2 pr-3 text-(--muted)">{ob.billingCode ?? '-'}</td>
                                            <td className="py-2 pr-3">
                                                <span className="pixel-tile-income border px-1.5 py-0.5 font-bold">
                                                    {ob.settlementRef ?? '-'}
                                                </span>
                                            </td>
                                            <td className="tabular-idr py-2 text-right font-bold">
                                                {formatIdr(ob.amountIdr)}
                                            </td>
                                        </tr>
                                    ))}
                            </tbody>
                        </table>
                    </div>
                </section>
            )}

            {/* Accountant Decision & Audit Trail */}
            <section className="pixel-panel p-5">
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-b-2 border-(--border-ui) pb-2">
                    <h3 className="font-display text-base font-bold text-(--ink)">
                        RIWAYAT KEPUTUSAN AKUNTAN (JEJAK AUDIT)
                    </h3>
                    <span className="font-mono text-xs text-(--muted)">{auditLogs.length} CATATAN PERMANEN</span>
                </div>
                {auditLogs.length === 0 ? (
                    <p className="text-sm text-(--muted)">
                        Belum ada keputusan persetujuan jurnal atau tutup buku yang tercatat pada periode ini.
                    </p>
                ) : (
                    <div className="overflow-x-auto">
                        <table className="w-full min-w-[460px] border-collapse text-left font-mono text-xs">
                            <thead>
                                <tr className="border-b border-(--border-ui) text-(--muted)">
                                    <th className="py-2 pr-3">KEPUTUSAN</th>
                                    <th className="py-2 pr-3">DOKUMEN / PERIODE</th>
                                    <th className="py-2">WAKTU TERCATAT</th>
                                </tr>
                            </thead>
                            <tbody>
                                {auditLogs.map((log) => (
                                    <tr key={log.id} className="border-b border-(--border-subtle) text-(--ink)">
                                        <td className="py-2 pr-3 font-bold">{auditActionLabel(log.action)}</td>
                                        <td className="py-2 pr-3">
                                            {log.entityType} ({log.entityId.slice(0, 8)})
                                        </td>
                                        <td className="py-2 text-(--muted)">{log.createdAt}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </section>

            {/* HITL Gate #2 Modal */}
            {showCloseModal && (
                <div
                    role="dialog"
                    aria-modal="true"
                    aria-label="Konfirmasi Tutup Buku Periode"
                    className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4"
                    onClick={() => setShowCloseModal(false)}
                >
                    <div
                        className="pixel-panel-strong flex w-full max-w-lg flex-col gap-4 p-6"
                        onClick={(event) => event.stopPropagation()}
                    >
                        <h4 className="font-display text-lg font-bold text-(--ink)">
                            HITL Gate 2: Setujui & Kunci Tutup Buku ({period.periodCode})
                        </h4>
                        <p className="text-sm leading-relaxed text-(--muted)">
                            Setelah dikunci menjadi CLOSED, tidak ada entri jurnal baru yang dapat dibukukan ke periode
                            ini. Pastikan seluruh nominal pada Laba Rugi dan Neraca telah Anda periksa.
                        </p>
                        <label className="flex cursor-pointer items-start gap-3 border border-(--border-ui) bg-(--bg) p-3 text-sm text-(--ink)">
                            <input
                                type="checkbox"
                                checked={confirmedCheck}
                                onChange={(e) => setConfirmedCheck(e.target.checked)}
                                className="mt-1 h-5 w-5 accent-current"
                            />
                            <span>
                                Saya telah memverifikasi seluruh persetujuan jurnal dan mengonfirmasi penguncian periode{' '}
                                {period.periodCode}.
                            </span>
                        </label>
                        <div className="flex flex-wrap justify-end gap-3">
                            <button
                                type="button"
                                onClick={() => setShowCloseModal(false)}
                                className="pixel-btn pixel-btn-secondary"
                            >
                                Batal (Esc)
                            </button>
                            <button
                                type="button"
                                disabled={!confirmedCheck || closing}
                                onClick={async () => {
                                    await onClosePeriod(period.id);
                                    setShowCloseModal(false);
                                }}
                                className="pixel-btn pixel-btn-income"
                            >
                                <PixelCheckIcon className="h-4 w-4" />
                                {closing ? 'Mengunci...' : 'Setujui & Kunci Tutup Buku'}
                            </button>
                        </div>
                    </div>
                </div>
            )}
        </div>
    );
}

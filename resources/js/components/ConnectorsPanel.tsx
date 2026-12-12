import { useState } from 'react';

import { formatIdr } from '../lib/api';
import type {
    ConnectorMode,
    ConnectorSystemType,
    FinanceTaxOverviewData,
    FinancialObligationItem,
} from '../types/arthasarva';
import { PixelCheckIcon, PixelLinkIcon } from './PixelIcons';

interface ConnectorsPanelProps {
    overview: FinanceTaxOverviewData | null;
    loading: boolean;
    onUpdateConnector: (systemType: ConnectorSystemType, mode: ConnectorMode, endpointUrl?: string) => Promise<void>;
}

function matchBadge(status: FinancialObligationItem['balanceMatchStatus']): { label: string; cls: string } {
    switch (status) {
        case 'MATCHED_SUFFICIENT':
            return { label: 'SALDO CUKUP', cls: 'pixel-tile-income' };
        case 'TIGHT_BUFFER':
            return { label: 'CADANGAN TIPIS', cls: 'pixel-tile-assets' };
        case 'SHORTFALL':
            return { label: 'SALDO KURANG', cls: 'pixel-tile-expenses' };
        case 'DUPLICATE_FLAG':
            return { label: 'TAGIHAN GANDA', cls: 'pixel-tile-expenses' };
        default:
            return { label: 'MENUNGGU CEK', cls: 'pixel-tile-savings' };
    }
}

function execBadge(status: FinancialObligationItem['executionStatus']): { label: string; cls: string } {
    switch (status) {
        case 'SETTLED':
            return { label: 'LUNAS / NTPN', cls: 'pixel-tile-income' };
        case 'PENDING_APPROVAL':
            return { label: 'MENUNGGU 1-KLIK', cls: 'pixel-tile-assets' };
        case 'REJECTED':
            return { label: 'DITOLAK', cls: 'pixel-tile-expenses' };
        default:
            return { label: 'TERTARIK', cls: 'pixel-tile-savings' };
    }
}

export function ConnectorsPanel({ overview, loading, onUpdateConnector }: ConnectorsPanelProps) {
    const [editingSystem, setEditingSystem] = useState<ConnectorSystemType | null>(null);
    const [endpointDraft, setEndpointDraft] = useState('');
    const [savingSystem, setSavingSystem] = useState<ConnectorSystemType | null>(null);

    if (loading || !overview) {
        return (
            <div className="pixel-panel p-5 font-mono text-xs text-(--muted)">
                Memeriksa koneksi ke Sistem Keuangan Perusahaan & Portal Pajak DJP...
            </div>
        );
    }

    const totalCash = overview.cashBalances.reduce((acc, item) => acc + item.balanceIdr, 0);

    return (
        <section className="flex flex-col gap-4">
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
                {/* External Connector Cards (Finance ERP + DJP Tax Portal) */}
                {overview.connections.map((conn) => {
                    const isEditing = editingSystem === conn.systemType;
                    return (
                        <div key={conn.id} className="pixel-panel flex flex-col justify-between gap-3 p-4">
                            <div className="flex items-start justify-between gap-2">
                                <div className="flex items-center gap-2">
                                    <span className="pixel-tile-savings flex h-8 w-8 shrink-0 items-center justify-center border">
                                        <PixelLinkIcon className="h-4 w-4" />
                                    </span>
                                    <div>
                                        <div className="font-mono text-[11px] font-bold text-(--muted)">
                                            {conn.systemType === 'FINANCE_ERP'
                                                ? 'SISTEM KEUANGAN PERUSAHAAN'
                                                : 'PORTAL PAJAK RESMI'}
                                        </div>
                                        <div className="font-display text-sm font-bold text-(--ink)">
                                            {conn.providerName}
                                        </div>
                                    </div>
                                </div>
                                <span className="pixel-tile-income border px-2 py-0.5 font-mono text-[11px] font-bold">
                                    {conn.status}
                                </span>
                            </div>

                            <div className="font-mono text-xs text-(--muted)">
                                Mode:{' '}
                                <span className="font-bold text-(--ink)">
                                    {conn.mode === 'SANDBOX' ? 'Simulator Sandbox Bawaan' : 'HTTP REST Endpoint'}
                                </span>
                                {conn.lastSyncedAt && (
                                    <div className="mt-0.5 truncate text-[11px]">
                                        Sinkronisasi terakhir: {conn.lastSyncedAt.slice(0, 19).replace('T', ' ')}
                                    </div>
                                )}
                            </div>

                            {isEditing ? (
                                <div className="flex flex-col gap-2 border-t border-(--border-subtle) pt-2">
                                    <input
                                        type="url"
                                        value={endpointDraft}
                                        onChange={(e) => setEndpointDraft(e.target.value)}
                                        placeholder="https://erp-staging.company.id/api"
                                        className="min-h-[38px] w-full border-2 border-(--border-ui) bg-(--bg) px-2.5 font-mono text-xs text-(--ink)"
                                    />
                                    <div className="flex flex-wrap gap-2">
                                        <button
                                            type="button"
                                            disabled={savingSystem === conn.systemType}
                                            onClick={async () => {
                                                setSavingSystem(conn.systemType);
                                                try {
                                                    await onUpdateConnector(
                                                        conn.systemType,
                                                        'HTTP_WEBHOOK',
                                                        endpointDraft,
                                                    );
                                                    setEditingSystem(null);
                                                } finally {
                                                    setSavingSystem(null);
                                                }
                                            }}
                                            className="pixel-btn pixel-btn-primary px-2.5 py-1.5 text-xs"
                                        >
                                            Simpan HTTP API
                                        </button>
                                        <button
                                            type="button"
                                            onClick={async () => {
                                                setSavingSystem(conn.systemType);
                                                try {
                                                    await onUpdateConnector(conn.systemType, 'SANDBOX');
                                                    setEditingSystem(null);
                                                } finally {
                                                    setSavingSystem(null);
                                                }
                                            }}
                                            className="pixel-btn pixel-btn-secondary px-2.5 py-1.5 text-xs"
                                        >
                                            Pakai Sandbox
                                        </button>
                                        <button
                                            type="button"
                                            onClick={() => setEditingSystem(null)}
                                            className="font-mono text-xs text-(--muted) underline"
                                        >
                                            Batal
                                        </button>
                                    </div>
                                </div>
                            ) : (
                                <div className="flex items-center justify-between border-t border-(--border-subtle) pt-2">
                                    <span className="font-mono text-[11px] text-(--muted)">
                                        {conn.systemType === 'FINANCE_ERP'
                                            ? 'AP Vendor & Saldo Kas Real-Time'
                                            : 'PPh 21, PPh Final & Kode Billing'}
                                    </span>
                                    <button
                                        type="button"
                                        onClick={() => {
                                            setEditingSystem(conn.systemType);
                                            setEndpointDraft(conn.endpointUrl ?? '');
                                        }}
                                        className="font-mono text-[11px] font-bold text-(--muted) underline hover:text-(--ink)"
                                    >
                                        Atur Endpoint
                                    </button>
                                </div>
                            )}
                        </div>
                    );
                })}

                {/* Live Cash Liquidity Snapshot Card */}
                <div className="pixel-panel-strong flex flex-col justify-between gap-3 p-4">
                    <div className="flex items-center justify-between">
                        <div>
                            <div className="font-mono text-[11px] font-bold text-(--muted)">
                                SALDO KAS & BANK TERVERIFIKASI
                            </div>
                            <div className="tabular-idr font-display text-xl font-bold text-(--ink)">
                                {formatIdr(totalCash)}
                            </div>
                        </div>
                        <span className="pixel-tile-assets border px-2 py-0.5 font-mono text-[11px] font-bold">
                            LIKUID
                        </span>
                    </div>

                    <div className="flex flex-col gap-1 border-t border-(--border-subtle) pt-2 font-mono text-xs">
                        {overview.cashBalances.map((bal) => (
                            <div key={bal.accountCode} className="flex items-center justify-between">
                                <span className="text-(--muted)">
                                    {bal.accountCode} {bal.accountName}
                                </span>
                                <span className="tabular-idr font-semibold text-(--ink)">
                                    {formatIdr(bal.balanceIdr)}
                                </span>
                            </div>
                        ))}
                        <div className="mt-1 flex items-center justify-between text-[11px] text-(--muted)">
                            <span>Cadangan pengaman min.</span>
                            <span className="tabular-idr">{formatIdr(overview.minimumReserveIdr)}</span>
                        </div>
                    </div>
                </div>
            </div>

            {/* Pulled Obligations & Cash Balance Match Table */}
            {overview.obligations.length > 0 && (
                <div className="pixel-panel p-4">
                    <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-b-2 border-(--border-ui) pb-2">
                        <div>
                            <h3 className="font-display text-sm font-bold text-(--ink)">
                                KEWAJIBAN KEUANGAN & PAJAK TERTARIK OLEH AGEN AI
                            </h3>
                            <p className="text-xs text-(--muted)">
                                Dicocokkan otomatis dengan saldo kas sebelum berkas pembayaran disiapkan.
                            </p>
                        </div>
                        <span className="pixel-tile-income flex items-center gap-1 border px-2.5 py-0.5 font-mono text-xs font-bold">
                            <PixelCheckIcon className="h-3.5 w-3.5" />
                            {overview.obligations.length} KEWAJIBAN
                        </span>
                    </div>

                    <div className="overflow-x-auto">
                        <table className="w-full min-w-[680px] border-collapse text-left text-xs">
                            <thead>
                                <tr className="border-b border-(--border-ui) font-mono text-[11px] text-(--muted)">
                                    <th className="py-2 pr-3">SUMBER & REF</th>
                                    <th className="py-2 pr-3">PIHAK / JENIS PAJAK</th>
                                    <th className="py-2 pr-3">KODE BILLING / REF LUNAS</th>
                                    <th className="py-2 pr-3 text-right">NOMINAL (IDR)</th>
                                    <th className="py-2 pr-3">CEK SALDO</th>
                                    <th className="py-2">STATUS</th>
                                </tr>
                            </thead>
                            <tbody>
                                {overview.obligations.map((ob) => {
                                    const matchInfo = matchBadge(ob.balanceMatchStatus);
                                    const execInfo = execBadge(ob.executionStatus);
                                    return (
                                        <tr key={ob.id} className="border-b border-(--border-subtle)">
                                            <td className="py-2.5 pr-3 font-mono">
                                                <div className="font-bold text-(--ink)">{ob.externalRef}</div>
                                                <div className="text-[11px] text-(--muted)">
                                                    {ob.sourceSystem === 'TAX_PORTAL' ? 'DJP Pajak' : 'ERP Keuangan'}
                                                </div>
                                            </td>
                                            <td className="py-2.5 pr-3">
                                                <div className="font-semibold text-(--ink)">{ob.counterpartyName}</div>
                                                <div className="font-mono text-[11px] text-(--muted)">
                                                    Jatuh tempo {ob.dueDate}
                                                    {ob.taxCode ? ` | KAP/KJS ${ob.taxCode}` : ''}
                                                </div>
                                            </td>
                                            <td className="py-2.5 pr-3 font-mono text-[11px]">
                                                {ob.settlementRef ? (
                                                    <span className="pixel-tile-income border px-1.5 py-0.5 font-bold">
                                                        {ob.settlementRef}
                                                    </span>
                                                ) : ob.billingCode ? (
                                                    <span className="text-(--ink)">Billing: {ob.billingCode}</span>
                                                ) : (
                                                    <span className="text-(--muted)">
                                                        Transfer Bank {ob.creditAccountCode}
                                                    </span>
                                                )}
                                            </td>
                                            <td className="tabular-idr py-2.5 pr-3 text-right font-mono font-bold text-(--ink)">
                                                {formatIdr(ob.amountIdr)}
                                            </td>
                                            <td className="py-2.5 pr-3">
                                                <span
                                                    className={`border px-2 py-0.5 font-mono text-[10px] font-bold ${matchInfo.cls}`}
                                                >
                                                    {matchInfo.label}
                                                </span>
                                            </td>
                                            <td className="py-2.5">
                                                <span
                                                    className={`border px-2 py-0.5 font-mono text-[10px] font-bold ${execInfo.cls}`}
                                                >
                                                    {execInfo.label}
                                                </span>
                                            </td>
                                        </tr>
                                    );
                                })}
                            </tbody>
                        </table>
                    </div>
                </div>
            )}
        </section>
    );
}

import { useEffect, useRef, useState } from 'react';

import { fetchDocumentBlobUrl, formatIdr } from '../lib/api';
import type { DocumentSummary } from '../types/arthasarva';
import { PixelDocIcon } from './PixelIcons';

interface DocumentInboxProps {
    workspaceId: string;
    documents: DocumentSummary[];
    loading: boolean;
    error: string | null;
    uploading: boolean;
    onRetry: () => void;
    onUploadFiles: (files: FileList | null) => Promise<void>;
}

function docTypeLabel(docType: DocumentSummary['docType']): string {
    if (docType === 'BANK_CSV' || docType === 'BANK_XLSX') {
        return 'MUTASI BANK';
    }
    if (docType === 'WA_TRANSFER') {
        return 'BUKTI TRANSFER';
    }
    return 'NOTA / STRUK';
}

function docStatusLabel(status: DocumentSummary['status']): string {
    if (status === 'PARSED') {
        return 'SUDAH DIBACA';
    }
    if (status === 'FAILED') {
        return 'GAGAL BACA';
    }
    return 'SIAP DIPERIKSA';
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
            <div className="pixel-tile-savings flex h-20 w-20 shrink-0 flex-col items-center justify-center border-2 font-mono text-xs font-bold">
                <span>CSV</span>
                <span className="text-[10px]">BANK</span>
            </div>
        );
    }

    if (!src) {
        return (
            <div className="flex h-20 w-20 shrink-0 items-center justify-center border-2 border-(--border-ui) bg-(--bg) font-mono text-[10px] text-(--muted)">
                NOTA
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

export function DocumentInbox({
    workspaceId,
    documents,
    loading,
    error,
    uploading,
    onRetry,
    onUploadFiles,
}: DocumentInboxProps) {
    const [dragging, setDragging] = useState(false);
    const fileInputRef = useRef<HTMLInputElement | null>(null);

    return (
        <div className="flex flex-col gap-5">
            {/* Drag & Drop + File Picker */}
            <div
                onDragOver={(e) => {
                    e.preventDefault();
                    setDragging(true);
                }}
                onDragLeave={() => setDragging(false)}
                onDrop={(e) => {
                    e.preventDefault();
                    setDragging(false);
                    void onUploadFiles(e.dataTransfer.files);
                }}
                className={`flex flex-col justify-between gap-4 border-2 border-dashed p-5 transition-colors sm:flex-row sm:items-center ${
                    dragging ? 'border-(--border-strong) bg-(--surface-alt)' : 'border-(--border-ui) bg-(--surface)'
                }`}
            >
                <div className="flex flex-col gap-1">
                    <h3 className="font-display text-base font-bold text-(--ink)">
                        Tambah Nota Belanja atau File Mutasi Bank
                    </h3>
                    <p className="text-sm text-(--muted)">
                        Seret berkas ke sini atau pilih file foto nota (JPG/PNG maks 10 MB) dan mutasi rekening
                        (CSV/XLSX maks 5 MB). Berkas yang sama persis otomatis ditolak agar tidak tercatat ganda.
                    </p>
                </div>

                <div className="shrink-0">
                    <input
                        ref={fileInputRef}
                        type="file"
                        accept=".png,.jpg,.jpeg,.csv,.xlsx"
                        aria-label="Pilih berkas nota atau mutasi bank"
                        onChange={(e) => {
                            void onUploadFiles(e.target.files);
                            if (fileInputRef.current) {
                                fileInputRef.current.value = '';
                            }
                        }}
                        className="sr-only"
                    />
                    <button
                        type="button"
                        disabled={uploading}
                        onClick={() => fileInputRef.current?.click()}
                        className="pixel-btn pixel-btn-secondary"
                    >
                        <PixelDocIcon className="h-4 w-4" />
                        {uploading ? 'Mengunggah...' : 'Unggah Berkas Baru'}
                    </button>
                </div>
            </div>

            {loading ? (
                <div className="pixel-panel p-6 font-mono text-sm text-(--muted)">
                    Memuat daftar nota dan mutasi rekening...
                </div>
            ) : error ? (
                <div className="pixel-panel-strong flex flex-col gap-3 p-6">
                    <p className="font-mono text-sm font-bold text-(--ink)">Koneksi Server Bermasalah</p>
                    <p className="text-sm text-(--muted)">{error}</p>
                    <div>
                        <button type="button" onClick={onRetry} className="pixel-btn pixel-btn-primary">
                            Coba Lagi
                        </button>
                    </div>
                </div>
            ) : documents.length === 0 ? (
                <div className="pixel-panel p-6">
                    <p className="text-sm text-(--muted)">
                        Belum ada dokumen di periode ini. Unggah foto nota atau klik Mulai Ulang Demo.
                    </p>
                </div>
            ) : (
                <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                    {documents.map((doc) => {
                        const vendor =
                            typeof doc.extractedPayload?.vendor === 'string' ? doc.extractedPayload.vendor : null;
                        const amountIdr =
                            typeof doc.extractedPayload?.amountIdr === 'number' ? doc.extractedPayload.amountIdr : null;

                        return (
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
                                            {docTypeLabel(doc.docType)}
                                        </span>
                                        <span
                                            className={`border px-2 py-0.5 font-mono text-[11px] font-bold ${
                                                doc.status === 'PARSED'
                                                    ? 'pixel-tile-income'
                                                    : doc.status === 'FAILED'
                                                      ? 'pixel-tile-expenses'
                                                      : 'pixel-tile-assets'
                                            }`}
                                        >
                                            {docStatusLabel(doc.status)}
                                        </span>
                                    </div>
                                    <h4 className="truncate font-display text-sm font-bold text-(--ink)">
                                        {doc.filename}
                                    </h4>
                                    {vendor && amountIdr !== null ? (
                                        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-(--border-subtle) pt-1.5 font-mono text-xs text-(--ink)">
                                            <span className="truncate">{vendor}</span>
                                            <span className="tabular-idr font-bold">{formatIdr(amountIdr)}</span>
                                        </div>
                                    ) : (
                                        <p className="text-xs text-(--muted)">
                                            {doc.docType === 'BANK_CSV' || doc.docType === 'BANK_XLSX'
                                                ? 'Rekening koran siap dicocokkan dengan seluruh nota.'
                                                : 'Menunggu dibaca otomatis oleh asisten AI.'}
                                        </p>
                                    )}
                                </div>
                            </article>
                        );
                    })}
                </div>
            )}
        </div>
    );
}

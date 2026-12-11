import { Head, Link } from '@inertiajs/react';

interface ErrorProps {
    error: {
        status: number;
        message: string;
    };
}

export default function ErrorPage({ error }: ErrorProps) {
    return (
        <>
            <Head title={`Kesalahan ${error.status} | ArthaSarva`} />
            <div className="flex min-h-dvh items-center justify-center bg-(--bg) p-6 text-(--ink)">
                <main className="pixel-panel-strong flex w-full max-w-md flex-col gap-4 p-6">
                    <div className="pixel-slab w-fit font-pixel text-3xl font-bold">{error.status}</div>
                    <h1 className="font-display text-xl font-bold text-(--ink)">Permintaan Tidak Dapat Diproses</h1>
                    <p className="text-sm text-(--muted)">{error.message}</p>
                    <div>
                        <Link href="/" className="pixel-btn pixel-btn-primary">
                            Kembali ke Workbench ArthaSarva
                        </Link>
                    </div>
                </main>
            </div>
        </>
    );
}

import { Link } from "@inertiajs/react";
import type { ReactNode } from "react";

/** Port of app/views/layouts/application.html.erb (signed-out header for now). */
export function ApplicationLayout({ children }: { children: ReactNode }) {
  return (
    <>
      <header className="sticky top-0 z-50 border-b border-border bg-card/70 backdrop-blur">
        <div className="mx-auto max-w-5xl px-5 h-14 flex items-center justify-between">
          <Link href="/" className="font-semibold tracking-tight text-gold">
            co-bot
          </Link>
        </div>
      </header>
      <main className="mx-auto max-w-5xl px-5 py-8">{children}</main>
    </>
  );
}

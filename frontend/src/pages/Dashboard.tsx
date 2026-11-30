import { Head, Link } from "@inertiajs/react";

import { Avatar } from "@/components/ui/avatar";
import { EmptyState } from "@/components/ui/empty-state";
import { PageHeader } from "@/components/ui/page-header";
import { ApplicationLayout } from "@/layouts/application";
import type { DashboardProps } from "@/types/generated/DashboardProps";

/**
 * Port of dashboard/index. Until login (Phase 3) every installed guild is
 * listed; Rails splits them into "manage" and "member" lists and adds
 * installable servers from the user's OAuth guilds.
 */
export default function Dashboard({ guilds, removedGuilds }: DashboardProps) {
  return (
    <ApplicationLayout>
      <Head title="Dashboard" />
      <PageHeader title="Your servers" subtitle="Servers where co-bot is installed and you have Manage Server." />

      {guilds.length === 0 && removedGuilds.length === 0 ? (
        <EmptyState>
          No servers yet. Join a Discord server where co-bot is installed, or install it on a server where you
          have <span className="text-foreground">Manage Server</span>.
        </EmptyState>
      ) : (
        <div className="grid gap-3 sm:grid-cols-2">
          {guilds.map((guild) => (
            <Link
              key={guild.id}
              href={`/guilds/${guild.id}`}
              className="flex items-center gap-3 rounded-xl border border-border bg-card hover:bg-secondary/40 p-4 transition"
            >
              <Avatar name={guild.name} size="md" />
              <div className="min-w-0">
                <div className="font-medium text-foreground truncate">{guild.name}</div>
                <div className="text-xs text-muted-foreground">Manage teams &amp; applications →</div>
              </div>
            </Link>
          ))}
        </div>
      )}

      {removedGuilds.length > 0 && (
        <div className="mt-8">
          <div className="text-sm font-medium text-foreground">co-bot was removed from these servers</div>
          <p className="text-xs text-muted-foreground mt-1">
            Your teams and applications are kept — re-invite the bot to pick up where you left off.
          </p>
          <div className="grid gap-3 sm:grid-cols-2 mt-3">
            {removedGuilds.map((guild) => (
              // Rails adds a "Re-invite" button here; its URL needs the Discord
              // client id, which arrives with OAuth config in Phase 3.
              <div key={guild.id} className="flex items-center gap-3 rounded-xl border border-border bg-card/50 p-4">
                <Avatar name={guild.name} size="md" />
                <div className="min-w-0 flex-1">
                  <div className="font-medium text-muted-foreground truncate">{guild.name}</div>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </ApplicationLayout>
  );
}

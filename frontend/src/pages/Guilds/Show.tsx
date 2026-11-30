import { Head, Link } from "@inertiajs/react";

import { DiscordText } from "@/components/discord-text";
import { Badge } from "@/components/ui/badge";
import { EmptyState } from "@/components/ui/empty-state";
import { PageHeader } from "@/components/ui/page-header";
import { Section } from "@/components/ui/section";
import { ApplicationLayout } from "@/layouts/application";
import { pluralize } from "@/lib/text";
import type { GuildPageProps } from "@/types/generated/GuildPageProps";

/**
 * Port of guilds/show, read-only. Rails' manager sections (server settings,
 * public apply page, log/events channels, role rewards) are forms backed by
 * Discord REST lookups, and arrive with auth and writes. The roster lists are
 * shown here as plain lists instead of their edit forms.
 */
export default function GuildShow({ guild, teams, categories, teamTypes }: GuildPageProps) {
  return (
    <ApplicationLayout>
      <Head title={guild.name} />
      <PageHeader title={guild.name} back={{ href: "/", label: "Servers" }} />

      <Section title="Teams">
        {teams.length === 0 ? (
          <EmptyState>
            No teams yet. Create one in Discord with{" "}
            <code className="text-foreground bg-secondary px-1.5 py-0.5 rounded">/team create</code>.
          </EmptyState>
        ) : (
          <div className="space-y-2">
            {teams.map((team) => (
              <Link
                key={team.id}
                href={`/guilds/${guild.id}/teams/${team.id}`}
                className="flex items-center justify-between rounded-xl border border-border bg-card hover:bg-secondary/40 px-4 py-3 transition"
              >
                <div className="min-w-0">
                  <div className="font-medium text-foreground">{team.name}</div>
                  {team.description && (
                    <div className="text-xs text-muted-foreground mt-0.5 truncate">
                      <DiscordText text={team.description} />
                    </div>
                  )}
                  <div className="text-xs text-muted-foreground mt-0.5">
                    {team.activeCount} active ·{" "}
                    <span className={team.pendingCount > 0 ? "text-gold" : undefined}>
                      {team.pendingCount} pending
                    </span>{" "}
                    · {pluralize(team.questionCount, "question")}
                  </div>
                </div>
                <span className="text-muted-foreground">→</span>
              </Link>
            ))}
          </div>
        )}
      </Section>

      <Section title="Roster settings" className="mt-12">
        <p className="text-xs text-muted-foreground -mt-1 mb-4">
          Teams pick from these lists. Edit them in Discord with{" "}
          <code className="text-muted-foreground bg-secondary px-1 py-0.5 rounded">/guild category|type</code>.
        </p>
        <div className="grid gap-6 md:grid-cols-2">
          <div>
            <h3 className="text-xs text-muted-foreground mb-2">Categories (directory headers)</h3>
            {categories.length === 0 ? (
              <EmptyState>No categories yet.</EmptyState>
            ) : (
              <div className="rounded-xl border border-border bg-card divide-y divide-border overflow-hidden">
                {categories.map((category) => (
                  <div key={category.id} className="px-4 py-3">
                    <div className="flex items-center gap-2">
                      <span className="text-sm text-foreground">{category.name}</span>
                      {category.proposalsEnabled && <Badge variant="gold">Accepting team proposals</Badge>}
                    </div>
                    {category.about && (
                      <p className="text-xs text-muted-foreground mt-1 line-clamp-2 whitespace-pre-line">
                        <DiscordText text={category.about} />
                      </p>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
          <div>
            <h3 className="text-xs text-muted-foreground mb-2">Team types</h3>
            {teamTypes.length === 0 ? (
              <EmptyState>No team types yet.</EmptyState>
            ) : (
              <div className="rounded-xl border border-border bg-card divide-y divide-border overflow-hidden">
                {teamTypes.map((type) => (
                  <div key={type.id} className="px-4 py-3 text-sm text-foreground">
                    {type.name}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </Section>
    </ApplicationLayout>
  );
}

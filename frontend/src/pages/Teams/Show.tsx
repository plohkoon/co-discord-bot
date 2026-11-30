import { Head } from "@inertiajs/react";
import type { ReactNode } from "react";

import { DiscordEmote, DiscordText } from "@/components/discord-text";
import { StatusBadge } from "@/components/status-badge";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { EmptyState } from "@/components/ui/empty-state";
import { PageHeader } from "@/components/ui/page-header";
import { Section } from "@/components/ui/section";
import { StatTile } from "@/components/ui/stat-tile";
import { ApplicationLayout } from "@/layouts/application";
import { pluralize } from "@/lib/text";
import { timeAgoInWords } from "@/lib/time";
import type { QuestionKind } from "@/types/generated/QuestionKind";
import type { TeamPageProps } from "@/types/generated/TeamPageProps";

const QUESTION_KINDS: Record<QuestionKind, string> = {
  short: "Short answer",
  paragraph: "Paragraph",
  choice: "Multiple choice",
  checkboxes: "Checkboxes",
  yes_no: "Yes / no",
};

function Detail({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="text-sm text-foreground mt-0.5">{children ?? <span className="text-muted-foreground">—</span>}</dd>
    </div>
  );
}

const text = (value: string | null) => (value ? <DiscordText text={value} /> : null);

/**
 * Port of teams/show, read-only: Rails renders the team's details as edit
 * forms (lead or Manage Server), which arrive with auth and writes. Member
 * rows aren't links yet: the membership page is Phase 5.
 */
export default function TeamShow({ guild, team, counts, members, questions, maxQuestions }: TeamPageProps) {
  return (
    <ApplicationLayout>
      <Head title={team.name} />
      <PageHeader title={team.name} back={{ href: `/guilds/${guild.id}`, label: guild.name }} />

      <div className="grid grid-cols-3 gap-3 mb-10">
        <StatTile value={counts.active} label="Active" />
        <StatTile value={counts.pending} label="Pending" accent={counts.pending > 0} />
        <StatTile value={counts.archived} label="Archived" />
      </div>

      <Section title="Team details" className="mb-12">
        <dl className="rounded-lg border border-border bg-card p-4 grid gap-4 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Detail label="Bio">{text(team.description)}</Detail>
          </div>
          <Detail label="Category">{team.category}</Detail>
          <Detail label="Team type">{team.teamType}</Detail>
          <Detail label="Game">{team.game}</Detail>
          <Detail label="Emote">{team.emote ? <DiscordEmote emote={team.emote} /> : null}</Detail>
          <Detail label="Progression">{text(team.progression)}</Detail>
          <Detail label="Requirements">{text(team.requirements)}</Detail>
          <Detail label="Date and time">{text(team.dateAndTime)}</Detail>
          <Detail label="Current needs">{text(team.currentNeeds)}</Detail>
          <Detail label="Position">{team.position}</Detail>
          <Detail label="Recruiting">
            {team.recruiting ? (
              <Badge variant="gold">Open to new applications</Badge>
            ) : (
              <span className="text-muted-foreground">
                <DiscordText text={team.closedMessage} />
              </span>
            )}
          </Detail>
        </dl>
      </Section>

      <Section title="Members" className="mb-12">
        {members.length === 0 ? (
          <EmptyState>No members yet. They'll appear here when people apply or receive the team role.</EmptyState>
        ) : (
          <div className="rounded-xl border border-border bg-card divide-y divide-border overflow-hidden">
            {members.map((member) => (
              <div key={member.id} className="flex items-center gap-3 px-4 py-3">
                <Avatar name={member.username} />
                <div className="flex-1 min-w-0">
                  <div className="text-sm text-foreground truncate">{member.name}</div>
                  <div className="text-xs text-muted-foreground">
                    {pluralize(member.applicationCount, "application")} · updated{" "}
                    {timeAgoInWords(member.updatedAt)} ago
                  </div>
                </div>
                <StatusBadge status={member.status} />
              </div>
            ))}
          </div>
        )}
      </Section>

      <Section title="Application questions" meta={`(${questions.length}/${maxQuestions})`}>
        <p className="text-xs text-muted-foreground -mt-1 mb-4">
          Shown to applicants in the{" "}
          <code className="text-muted-foreground bg-secondary px-1 py-0.5 rounded">/apply</code> modal.
        </p>
        {questions.length === 0 ? (
          <EmptyState>No questions.</EmptyState>
        ) : (
          <ol className="rounded-xl border border-border bg-card divide-y divide-border overflow-hidden">
            {questions.map((question) => (
              <li key={question.id} className="px-4 py-3">
                <div className="flex items-center gap-2">
                  <span className="text-sm text-foreground">{question.label}</span>
                  <Badge>{QUESTION_KINDS[question.style]}</Badge>
                  {question.required && <Badge variant="blue">Required</Badge>}
                </div>
                {question.description && (
                  <p className="text-xs text-muted-foreground mt-1">{question.description}</p>
                )}
              </li>
            ))}
          </ol>
        )}
      </Section>
    </ApplicationLayout>
  );
}

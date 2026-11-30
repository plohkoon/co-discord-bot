import { Head } from "@inertiajs/react";

import { Card } from "@/components/ui/card";
import { ApplicationLayout } from "@/layouts/application";
import type { HomeProps } from "@/types/generated/HomeProps";

export default function Home({ guilds }: HomeProps) {
  return (
    <ApplicationLayout>
      <Head title="Servers" />
      <h1 className="text-2xl font-semibold tracking-tight">Servers</h1>
      <p className="mt-1 text-sm text-muted-foreground">
        Read from the Rails database by the Rust app. Unauthenticated: development only.
      </p>

      {guilds.length === 0 ? (
        <Card className="mt-6 p-6 text-sm text-muted-foreground">No installed servers yet.</Card>
      ) : (
        <ul className="mt-6 grid gap-3 sm:grid-cols-2">
          {guilds.map((guild) => (
            <li key={guild.id}>
              <Card>
                <div className="font-medium">{guild.name}</div>
                <div className="mt-1 text-sm text-muted-foreground">
                  {guild.teamCount} {guild.teamCount === 1 ? "team" : "teams"}
                </div>
              </Card>
            </li>
          ))}
        </ul>
      )}
    </ApplicationLayout>
  );
}

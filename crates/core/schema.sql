CREATE TABLE "guild_events" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "announcement_message_id" bigint, "channel_id" bigint, "cleaned_up_at" datetime(6), "created_at" datetime(6) NOT NULL, "description" text, "discord_event_id" bigint NOT NULL, "ended_at" datetime(6), "guild_id" bigint NOT NULL, "name" varchar DEFAULT '' NOT NULL, "scheduled_end_time" datetime(6), "scheduled_start_time" datetime(6), "start_message_id" bigint, "status" integer DEFAULT 1 NOT NULL, "updated_at" datetime(6) NOT NULL);
CREATE UNIQUE INDEX "index_guild_events_on_guild_id_and_discord_event_id" ON "guild_events" ("guild_id", "discord_event_id") /*application='CoBot'*/;
CREATE TABLE "guilds" ("created_at" datetime(6) NOT NULL, "description" text, "events_channel_id" bigint, "id" bigint NOT NULL, "important_log_channel_id" bigint, "invite_url" varchar, "log_channel_id" bigint, "name" varchar DEFAULT '' NOT NULL, "removed_at" datetime(6), "slug" varchar, "time_zone" varchar DEFAULT 'UTC' NOT NULL, "updated_at" datetime(6) NOT NULL, "team_proposals_channel_id" bigint /*application='CoBot'*/);
CREATE UNIQUE INDEX "index_guilds_on_id" ON "guilds" ("id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_guilds_on_slug" ON "guilds" ("slug") /*application='CoBot'*/;
CREATE TABLE "warcraft_logs_zones" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "closed" boolean DEFAULT FALSE NOT NULL, "created_at" datetime(6) NOT NULL, "expansion_id" integer, "expansion_name" varchar, "kind" varchar DEFAULT 'raid' NOT NULL, "name" varchar, "synced_at" datetime(6), "updated_at" datetime(6) NOT NULL, "wcl_id" integer NOT NULL);
CREATE INDEX "index_warcraft_logs_zones_on_closed_and_expansion_id" ON "warcraft_logs_zones" ("closed", "expansion_id") /*application='CoBot'*/;
CREATE INDEX "index_warcraft_logs_zones_on_kind" ON "warcraft_logs_zones" ("kind") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_warcraft_logs_zones_on_wcl_id" ON "warcraft_logs_zones" ("wcl_id") /*application='CoBot'*/;
CREATE TABLE "wow_encounters" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "journal_id" bigint NOT NULL, "name" varchar, "normalized_name" varchar, "raid_slug" varchar, "synced_at" datetime(6), "updated_at" datetime(6) NOT NULL, "wcl_zone_id" integer);
CREATE UNIQUE INDEX "index_wow_encounters_on_journal_id" ON "wow_encounters" ("journal_id") /*application='CoBot'*/;
CREATE INDEX "index_wow_encounters_on_normalized_name" ON "wow_encounters" ("normalized_name") /*application='CoBot'*/;
CREATE INDEX "index_wow_encounters_on_raid_slug" ON "wow_encounters" ("raid_slug") /*application='CoBot'*/;
CREATE INDEX "index_wow_encounters_on_wcl_zone_id" ON "wow_encounters" ("wcl_zone_id") /*application='CoBot'*/;
CREATE TABLE "wow_mythic_plus_cutoffs" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "captured_at" datetime(6) NOT NULL, "created_at" datetime(6) NOT NULL, "faction" varchar NOT NULL, "min_score" decimal(8,2) NOT NULL, "population_count" integer, "quantile" decimal(6,5), "quantile_key" varchar NOT NULL, "region" varchar NOT NULL, "season_slug" varchar NOT NULL, "total_population" integer, "updated_at" datetime(6) NOT NULL);
CREATE UNIQUE INDEX "index_mplus_cutoffs_on_season_region_faction_key_score" ON "wow_mythic_plus_cutoffs" ("season_slug", "region", "faction", "quantile_key", "min_score") /*application='CoBot'*/;
CREATE INDEX "idx_on_season_slug_region_quantile_key_b986ad4ef5" ON "wow_mythic_plus_cutoffs" ("season_slug", "region", "quantile_key") /*application='CoBot'*/;
CREATE TABLE "wow_pvp_cutoffs" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "achievement_name" varchar, "bracket_type" varchar NOT NULL, "captured_at" datetime(6) NOT NULL, "created_at" datetime(6) NOT NULL, "rating_cutoff" integer NOT NULL, "season_id" integer NOT NULL, "specialization_id" integer, "specialization_name" varchar, "updated_at" datetime(6) NOT NULL);
CREATE UNIQUE INDEX "index_pvp_cutoffs_on_season_bracket_spec_rating" ON "wow_pvp_cutoffs" ("season_id", "bracket_type", "specialization_id", "rating_cutoff") /*application='CoBot'*/;
CREATE TABLE "wow_pvp_seasons" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "blizzard_id" integer NOT NULL, "created_at" datetime(6) NOT NULL, "current" boolean DEFAULT FALSE NOT NULL, "name" varchar, "starts_at" datetime(6), "synced_at" datetime(6), "updated_at" datetime(6) NOT NULL);
CREATE UNIQUE INDEX "index_wow_pvp_seasons_on_blizzard_id" ON "wow_pvp_seasons" ("blizzard_id") /*application='CoBot'*/;
CREATE TABLE "wow_pvp_tiers" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "blizzard_id" integer NOT NULL, "bracket_type" varchar, "created_at" datetime(6) NOT NULL, "max_rating" integer, "min_rating" integer, "name" varchar, "synced_at" datetime(6), "updated_at" datetime(6) NOT NULL);
CREATE UNIQUE INDEX "index_wow_pvp_tiers_on_blizzard_id" ON "wow_pvp_tiers" ("blizzard_id") /*application='CoBot'*/;
CREATE TABLE "wow_raids" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "boss_count" integer, "created_at" datetime(6) NOT NULL, "expansion_id" integer, "name" varchar, "short_name" varchar, "slug" varchar NOT NULL, "synced_at" datetime(6), "updated_at" datetime(6) NOT NULL);
CREATE UNIQUE INDEX "index_wow_raids_on_slug" ON "wow_raids" ("slug") /*application='CoBot'*/;
CREATE TABLE "wow_recipes" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "category" varchar, "created_at" datetime(6) NOT NULL, "name" varchar NOT NULL, "profession_id" integer, "profession_name" varchar, "recipe_id" bigint NOT NULL, "skill_tier_id" integer, "skill_tier_name" varchar, "synced_at" datetime(6), "updated_at" datetime(6) NOT NULL);
CREATE INDEX "index_wow_recipes_on_name" ON "wow_recipes" ("name") /*application='CoBot'*/;
CREATE INDEX "index_wow_recipes_on_profession_id" ON "wow_recipes" ("profession_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_wow_recipes_on_recipe_id" ON "wow_recipes" ("recipe_id") /*application='CoBot'*/;
CREATE INDEX "index_wow_recipes_on_skill_tier_id" ON "wow_recipes" ("skill_tier_id") /*application='CoBot'*/;
CREATE TABLE "wow_seasons" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "ends_at" datetime(6), "expansion_id" integer, "name" varchar, "ranked" boolean DEFAULT FALSE NOT NULL, "short_name" varchar, "slug" varchar NOT NULL, "starts_at" datetime(6), "synced_at" datetime(6), "updated_at" datetime(6) NOT NULL);
CREATE INDEX "index_wow_seasons_on_ranked_and_ends_at" ON "wow_seasons" ("ranked", "ends_at") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_wow_seasons_on_slug" ON "wow_seasons" ("slug") /*application='CoBot'*/;
CREATE TABLE "wow_token_prices" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "price" bigint NOT NULL, "recorded_at" datetime(6) NOT NULL, "region" varchar NOT NULL, "updated_at" datetime(6) NOT NULL);
CREATE UNIQUE INDEX "index_wow_token_prices_on_region_and_recorded_at" ON "wow_token_prices" ("region", "recorded_at") /*application='CoBot'*/;
CREATE TABLE "absence_digests" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "digest_on" date NOT NULL, "guild_id" bigint NOT NULL, "lead_channel_id" bigint, "lead_message_id" bigint, "sent_at" datetime(6), "status" integer DEFAULT 0 NOT NULL, "team_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_665ddd134d"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_fdcf3a6a95"
FOREIGN KEY ("team_id")
  REFERENCES "teams" ("id")
);
CREATE INDEX "index_absence_digests_on_guild_id" ON "absence_digests" ("guild_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_absence_digests_on_team_id_and_digest_on" ON "absence_digests" ("team_id", "digest_on") /*application='CoBot'*/;
CREATE TABLE "absences" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "absence_on" date NOT NULL, "cancelled_at" datetime(6), "cancelled_by_discord_id" bigint, "created_at" datetime(6) NOT NULL, "created_by_discord_id" bigint NOT NULL, "discord_user_id" bigint NOT NULL, "discord_username" varchar DEFAULT '' NOT NULL, "guild_id" bigint NOT NULL, "note" text, "status" integer DEFAULT 0 NOT NULL, "team_id" integer NOT NULL, "team_membership_id" integer, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_41b9212a96"
FOREIGN KEY ("team_membership_id")
  REFERENCES "team_memberships" ("id")
, CONSTRAINT "fk_rails_5482be8243"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_8c80063e07"
FOREIGN KEY ("team_id")
  REFERENCES "teams" ("id")
);
CREATE INDEX "index_absences_on_discord_user_id_and_absence_on" ON "absences" ("discord_user_id", "absence_on") /*application='CoBot'*/;
CREATE INDEX "index_absences_on_guild_id" ON "absences" ("guild_id") /*application='CoBot'*/;
CREATE INDEX "index_absences_on_team_id_and_absence_on" ON "absences" ("team_id", "absence_on") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_absences_one_active_per_user_team_day" ON "absences" ("team_id", "discord_user_id", "absence_on") WHERE status = 0 /*application='CoBot'*/;
CREATE INDEX "index_absences_on_team_id" ON "absences" ("team_id") /*application='CoBot'*/;
CREATE TABLE "application_answers" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "answer" text DEFAULT '' NOT NULL, "created_at" datetime(6) NOT NULL, "guild_id" bigint NOT NULL, "position" integer DEFAULT 0 NOT NULL, "question_key" varchar NOT NULL, "question_label" varchar NOT NULL, "team_application_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_dd18271bfb"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_c039274d49"
FOREIGN KEY ("team_application_id")
  REFERENCES "team_applications" ("id")
);
CREATE INDEX "index_application_answers_on_team_application_id_and_position" ON "application_answers" ("team_application_id", "position") /*application='CoBot'*/;
CREATE INDEX "index_application_answers_on_team_application_id" ON "application_answers" ("team_application_id") /*application='CoBot'*/;
CREATE TABLE "application_questions" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "guild_id" bigint NOT NULL, "key" varchar NOT NULL, "label" varchar NOT NULL, "max_length" integer, "min_length" integer, "placeholder" varchar, "position" integer DEFAULT 0 NOT NULL, "required" boolean DEFAULT TRUE NOT NULL, "style" integer DEFAULT 0 NOT NULL, "team_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, "description" varchar /*application='CoBot'*/, "options" text /*application='CoBot'*/, CONSTRAINT "fk_rails_0882f0d7ec"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_6c9e38d158"
FOREIGN KEY ("team_id")
  REFERENCES "teams" ("id")
);
CREATE INDEX "index_application_questions_on_guild_id" ON "application_questions" ("guild_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_application_questions_on_team_id_and_key" ON "application_questions" ("team_id", "key") /*application='CoBot'*/;
CREATE INDEX "index_application_questions_on_team_id_and_position" ON "application_questions" ("team_id", "position") /*application='CoBot'*/;
CREATE INDEX "index_application_questions_on_team_id" ON "application_questions" ("team_id") /*application='CoBot'*/;
CREATE TABLE "battle_net_accounts" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "battle_net_id" bigint NOT NULL, "battle_tag" varchar, "characters_synced_at" datetime(6), "created_at" datetime(6) NOT NULL, "linked_at" datetime(6) NOT NULL, "region" varchar NOT NULL, "updated_at" datetime(6) NOT NULL, "user_id" integer NOT NULL, CONSTRAINT "fk_rails_e9306b3a66"
FOREIGN KEY ("user_id")
  REFERENCES "users" ("id")
);
CREATE INDEX "index_battle_net_accounts_on_battle_net_id" ON "battle_net_accounts" ("battle_net_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_battle_net_accounts_on_user_id_and_battle_net_id" ON "battle_net_accounts" ("user_id", "battle_net_id") /*application='CoBot'*/;
CREATE INDEX "index_battle_net_accounts_on_user_id" ON "battle_net_accounts" ("user_id") /*application='CoBot'*/;
CREATE TABLE "membership_notes" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "author_discord_id" bigint NOT NULL, "author_username" varchar DEFAULT '' NOT NULL, "body" text DEFAULT '' NOT NULL, "created_at" datetime(6) NOT NULL, "guild_id" bigint NOT NULL, "team_membership_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_71dc0fd0d1"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_44be0bb955"
FOREIGN KEY ("team_membership_id")
  REFERENCES "team_memberships" ("id")
);
CREATE INDEX "index_membership_notes_on_guild_id" ON "membership_notes" ("guild_id") /*application='CoBot'*/;
CREATE INDEX "index_membership_notes_on_team_membership_id" ON "membership_notes" ("team_membership_id") /*application='CoBot'*/;
CREATE TABLE "role_reward_grants" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "discord_user_id" bigint NOT NULL, "granted_at" datetime(6) NOT NULL, "role_reward_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_52519cf506"
FOREIGN KEY ("role_reward_id")
  REFERENCES "role_rewards" ("id")
);
CREATE UNIQUE INDEX "index_role_reward_grants_on_role_reward_id_and_discord_user_id" ON "role_reward_grants" ("role_reward_id", "discord_user_id") /*application='CoBot'*/;
CREATE TABLE "role_rewards" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "achievement_name" varchar, "auto_revoke" boolean DEFAULT FALSE NOT NULL, "created_at" datetime(6) NOT NULL, "discord_role_id" bigint NOT NULL, "guild_id" bigint NOT NULL, "kind" varchar NOT NULL, "pvp_bracket_type" varchar, "threshold" integer, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_1a9c52ec2b"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
);
CREATE INDEX "index_role_rewards_on_guild_id" ON "role_rewards" ("guild_id") /*application='CoBot'*/;
CREATE TABLE "team_applications" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "character_input" varchar, "character_resolved_at" datetime(6), "created_at" datetime(6) NOT NULL, "decided_at" datetime(6), "decided_by_discord_id" bigint, "discord_user_id" bigint NOT NULL, "discord_username" varchar DEFAULT '' NOT NULL, "guild_id" bigint NOT NULL, "paused_at" datetime(6), "paused_by_discord_id" bigint, "review_channel_id" bigint, "review_message_id" bigint, "source" integer DEFAULT 0 NOT NULL, "status" integer DEFAULT 0 NOT NULL, "team_id" integer NOT NULL, "team_membership_id" integer, "timeline_started_at" datetime(6), "updated_at" datetime(6) NOT NULL, "wow_character_id" integer, CONSTRAINT "fk_rails_b5308939c7"
FOREIGN KEY ("team_id")
  REFERENCES "teams" ("id")
, CONSTRAINT "fk_rails_a380280112"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_07a278ec42"
FOREIGN KEY ("team_membership_id")
  REFERENCES "team_memberships" ("id")
, CONSTRAINT "fk_rails_ce26bef466"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
 ON DELETE SET NULL);
CREATE INDEX "index_team_applications_on_discord_user_id" ON "team_applications" ("discord_user_id") /*application='CoBot'*/;
CREATE INDEX "index_team_applications_on_guild_id" ON "team_applications" ("guild_id") /*application='CoBot'*/;
CREATE INDEX "idx_on_team_id_discord_user_id_status_801561e00c" ON "team_applications" ("team_id", "discord_user_id", "status") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_team_applications_one_pending_per_user" ON "team_applications" ("team_id", "discord_user_id") WHERE status = 0 /*application='CoBot'*/;
CREATE INDEX "index_team_applications_on_team_id" ON "team_applications" ("team_id") /*application='CoBot'*/;
CREATE INDEX "index_team_applications_on_team_membership_id" ON "team_applications" ("team_membership_id") /*application='CoBot'*/;
CREATE INDEX "index_team_applications_on_wow_character_id" ON "team_applications" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "team_memberships" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "discord_user_id" bigint NOT NULL, "discord_username" varchar DEFAULT '' NOT NULL, "guild_id" bigint NOT NULL, "joined_at" datetime(6), "left_at" datetime(6), "status" integer DEFAULT 0 NOT NULL, "team_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, "wow_character_id" integer, CONSTRAINT "fk_rails_61c29b529e"
FOREIGN KEY ("team_id")
  REFERENCES "teams" ("id")
, CONSTRAINT "fk_rails_d44370fe8b"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_6a3c31303b"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
 ON DELETE SET NULL);
CREATE INDEX "index_team_memberships_on_guild_id" ON "team_memberships" ("guild_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_team_memberships_on_team_id_and_discord_user_id" ON "team_memberships" ("team_id", "discord_user_id") /*application='CoBot'*/;
CREATE INDEX "index_team_memberships_on_team_id_and_status" ON "team_memberships" ("team_id", "status") /*application='CoBot'*/;
CREATE INDEX "index_team_memberships_on_team_id" ON "team_memberships" ("team_id") /*application='CoBot'*/;
CREATE INDEX "index_team_memberships_on_wow_character_id" ON "team_memberships" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "team_officers" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "discord_user_id" bigint NOT NULL, "discord_username" varchar DEFAULT '' NOT NULL, "guild_id" bigint NOT NULL, "team_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_a8937b5642"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_eacbc7ae66"
FOREIGN KEY ("team_id")
  REFERENCES "teams" ("id")
);
CREATE INDEX "index_team_officers_on_guild_id" ON "team_officers" ("guild_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_team_officers_on_team_id_and_discord_user_id" ON "team_officers" ("team_id", "discord_user_id") /*application='CoBot'*/;
CREATE TABLE "team_types" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "guild_id" bigint NOT NULL, "name" varchar NOT NULL, "position" integer DEFAULT 0 NOT NULL, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_08fe2be70b"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
);
CREATE UNIQUE INDEX "index_team_types_on_guild_id_and_name" ON "team_types" ("guild_id", "name") /*application='CoBot'*/;
CREATE INDEX "index_team_types_on_guild_id" ON "team_types" ("guild_id") /*application='CoBot'*/;
CREATE TABLE "users" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "authenticated_at" datetime(6), "avatar" varchar, "created_at" datetime(6) NOT NULL, "discord_battle_net_id" varchar, "discord_battle_tag" varchar, "discord_id" bigint NOT NULL, "global_name" varchar, "installable_guilds" text, "main_wow_character_id" integer, "updated_at" datetime(6) NOT NULL, "username" varchar DEFAULT '' NOT NULL, CONSTRAINT "fk_rails_5a2d6e53bb"
FOREIGN KEY ("main_wow_character_id")
  REFERENCES "wow_characters" ("id")
 ON DELETE SET NULL);
CREATE UNIQUE INDEX "index_users_on_discord_id" ON "users" ("discord_id") /*application='CoBot'*/;
CREATE INDEX "index_users_on_main_wow_character_id" ON "users" ("main_wow_character_id") /*application='CoBot'*/;
CREATE TABLE "warcraft_logs_rankings" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "all_stars_points" decimal(10,2), "all_stars_rank" integer, "all_stars_rank_percent" integer, "best_performance_average" decimal(6,2), "created_at" datetime(6) NOT NULL, "difficulty" integer NOT NULL, "fetched_at" datetime(6) NOT NULL, "median_performance_average" decimal(6,2), "metric" varchar, "spec_name" varchar, "total_kills" integer, "updated_at" datetime(6) NOT NULL, "wcl_zone_id" integer NOT NULL, "wow_character_id" integer NOT NULL, CONSTRAINT "fk_rails_4ca994c370"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
);
CREATE UNIQUE INDEX "index_wcl_rankings_on_character_zone_difficulty" ON "warcraft_logs_rankings" ("wow_character_id", "wcl_zone_id", "difficulty") /*application='CoBot'*/;
CREATE INDEX "index_warcraft_logs_rankings_on_wow_character_id" ON "warcraft_logs_rankings" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "wow_character_achievements" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "blizzard_id" bigint NOT NULL, "category" varchar NOT NULL, "completed_at" datetime(6), "created_at" datetime(6) NOT NULL, "name" varchar NOT NULL, "updated_at" datetime(6) NOT NULL, "wow_character_id" integer NOT NULL, CONSTRAINT "fk_rails_94dd30426a"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
);
CREATE UNIQUE INDEX "idx_on_wow_character_id_blizzard_id_d5604c9dd7" ON "wow_character_achievements" ("wow_character_id", "blizzard_id") /*application='CoBot'*/;
CREATE INDEX "idx_on_wow_character_id_category_574307f2d2" ON "wow_character_achievements" ("wow_character_id", "category") /*application='CoBot'*/;
CREATE INDEX "index_wow_character_achievements_on_wow_character_id" ON "wow_character_achievements" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "wow_character_profession_tiers" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "known_recipe_count" integer DEFAULT 0, "max_skill_points" integer, "name" varchar NOT NULL, "skill_points" integer, "tier_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, "wow_character_profession_id" integer NOT NULL, CONSTRAINT "fk_rails_b419995d4e"
FOREIGN KEY ("wow_character_profession_id")
  REFERENCES "wow_character_professions" ("id")
);
CREATE UNIQUE INDEX "index_profession_tiers_on_profession_and_tier" ON "wow_character_profession_tiers" ("wow_character_profession_id", "tier_id") /*application='CoBot'*/;
CREATE INDEX "index_profession_tiers_on_profession_id" ON "wow_character_profession_tiers" ("wow_character_profession_id") /*application='CoBot'*/;
CREATE TABLE "wow_character_professions" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "kind" varchar NOT NULL, "name" varchar NOT NULL, "profession_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, "wow_character_id" integer NOT NULL, CONSTRAINT "fk_rails_b01b488c31"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
);
CREATE INDEX "index_wow_character_professions_on_name" ON "wow_character_professions" ("name") /*application='CoBot'*/;
CREATE UNIQUE INDEX "idx_on_wow_character_id_profession_id_5a42f076e3" ON "wow_character_professions" ("wow_character_id", "profession_id") /*application='CoBot'*/;
CREATE INDEX "index_wow_character_professions_on_wow_character_id" ON "wow_character_professions" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "wow_character_pvp_ratings" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "bracket" varchar NOT NULL, "bracket_type" varchar NOT NULL, "created_at" datetime(6) NOT NULL, "fetched_at" datetime(6) NOT NULL, "lost" integer DEFAULT 0, "played" integer DEFAULT 0, "rating" integer, "season_id" integer NOT NULL, "spec_slug" varchar, "tier_id" integer, "updated_at" datetime(6) NOT NULL, "weekly_lost" integer DEFAULT 0, "weekly_played" integer DEFAULT 0, "weekly_won" integer DEFAULT 0, "won" integer DEFAULT 0, "wow_character_id" integer NOT NULL, CONSTRAINT "fk_rails_3ef661fe0f"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
);
CREATE INDEX "idx_on_season_id_bracket_type_rating_7cc2935634" ON "wow_character_pvp_ratings" ("season_id", "bracket_type", "rating") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_pvp_ratings_on_character_season_bracket" ON "wow_character_pvp_ratings" ("wow_character_id", "season_id", "bracket") /*application='CoBot'*/;
CREATE INDEX "index_wow_character_pvp_ratings_on_wow_character_id" ON "wow_character_pvp_ratings" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "wow_character_raids" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "fetched_at" datetime(6) NOT NULL, "heroic_bosses_killed" integer DEFAULT 0, "mythic_bosses_killed" integer DEFAULT 0, "normal_bosses_killed" integer DEFAULT 0, "raid_slug" varchar NOT NULL, "summary" varchar, "total_bosses" integer, "updated_at" datetime(6) NOT NULL, "wow_character_id" integer NOT NULL, CONSTRAINT "fk_rails_5eb3ec3cf5"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
);
CREATE UNIQUE INDEX "index_wow_character_raids_on_wow_character_id_and_raid_slug" ON "wow_character_raids" ("wow_character_id", "raid_slug") /*application='CoBot'*/;
CREATE INDEX "index_wow_character_raids_on_wow_character_id" ON "wow_character_raids" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "wow_character_recipes" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "recipe_id" bigint NOT NULL, "updated_at" datetime(6) NOT NULL, "wow_character_id" integer NOT NULL, CONSTRAINT "fk_rails_d87eee0d53"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
);
CREATE INDEX "index_wow_character_recipes_on_recipe_id" ON "wow_character_recipes" ("recipe_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_wow_character_recipes_on_wow_character_id_and_recipe_id" ON "wow_character_recipes" ("wow_character_id", "recipe_id") /*application='CoBot'*/;
CREATE INDEX "index_wow_character_recipes_on_wow_character_id" ON "wow_character_recipes" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "wow_character_seasons" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "fetched_at" datetime(6) NOT NULL, "score_all" decimal(7,1), "score_dps" decimal(7,1), "score_healer" decimal(7,1), "score_tank" decimal(7,1), "season_slug" varchar NOT NULL, "updated_at" datetime(6) NOT NULL, "wow_character_id" integer NOT NULL, CONSTRAINT "fk_rails_bf1234bcb2"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
);
CREATE INDEX "index_wow_character_seasons_on_season_slug" ON "wow_character_seasons" ("season_slug") /*application='CoBot'*/;
CREATE UNIQUE INDEX "idx_on_wow_character_id_season_slug_bfdce2c589" ON "wow_character_seasons" ("wow_character_id", "season_slug") /*application='CoBot'*/;
CREATE INDEX "index_wow_character_seasons_on_wow_character_id" ON "wow_character_seasons" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "wow_characters" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "achievements_refreshed_at" datetime(6), "active_spec" varchar, "average_item_level" integer, "battle_net_account_id" integer, "blizzard_id" bigint NOT NULL, "claimed_at" datetime(6), "created_at" datetime(6) NOT NULL, "faction" varchar, "guild_name" varchar, "honor_level" integer, "honorable_kills" bigint, "item_level" integer, "last_login_at" datetime(6), "level" integer, "missing_at" datetime(6), "mythic_rating" decimal(7,2), "name" varchar NOT NULL, "playable_class" varchar, "playable_race" varchar, "professions_refreshed_at" datetime(6), "pvp_refreshed_at" datetime(6), "raider_io_refreshed_at" datetime(6), "raider_io_role" varchar, "raider_io_score" decimal(7,1), "realm" varchar NOT NULL, "realm_id" bigint, "realm_slug" varchar NOT NULL, "refreshed_at" datetime(6), "region" varchar, "updated_at" datetime(6) NOT NULL, "user_id" integer, "verified_at" datetime(6), "warcraft_logs_id" integer, "warcraft_logs_missing_at" datetime(6), "warcraft_logs_refreshed_at" datetime(6), CONSTRAINT "fk_rails_c176e4964a"
FOREIGN KEY ("battle_net_account_id")
  REFERENCES "battle_net_accounts" ("id")
, CONSTRAINT "fk_rails_a5ecef84f6"
FOREIGN KEY ("user_id")
  REFERENCES "users" ("id")
);
CREATE INDEX "index_wow_characters_on_achievements_refreshed_at" ON "wow_characters" ("achievements_refreshed_at") /*application='CoBot'*/;
CREATE INDEX "index_wow_characters_on_battle_net_account_id" ON "wow_characters" ("battle_net_account_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_wow_characters_on_blizzard_id" ON "wow_characters" ("blizzard_id") /*application='CoBot'*/;
CREATE INDEX "index_wow_characters_on_raider_io_refreshed_at" ON "wow_characters" ("raider_io_refreshed_at") /*application='CoBot'*/;
CREATE INDEX "index_wow_characters_on_refreshed_at" ON "wow_characters" ("refreshed_at") /*application='CoBot'*/;
CREATE INDEX "index_wow_characters_on_user_id" ON "wow_characters" ("user_id") /*application='CoBot'*/;
CREATE TABLE "wowaudit_characters" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "character_class" varchar, "created_at" datetime(6) NOT NULL, "guild_id" bigint NOT NULL, "name" varchar NOT NULL, "realm" varchar, "role" varchar, "synced_at" datetime(6) NOT NULL, "team_id" integer NOT NULL, "updated_at" datetime(6) NOT NULL, "wow_character_id" integer, "wowaudit_id" integer NOT NULL, CONSTRAINT "fk_rails_2c561d7339"
FOREIGN KEY ("team_id")
  REFERENCES "teams" ("id")
, CONSTRAINT "fk_rails_9723648101"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_a67acb871e"
FOREIGN KEY ("wow_character_id")
  REFERENCES "wow_characters" ("id")
);
CREATE INDEX "index_wowaudit_characters_on_guild_id_and_name" ON "wowaudit_characters" ("guild_id", "name") /*application='CoBot'*/;
CREATE INDEX "index_wowaudit_characters_on_guild_id" ON "wowaudit_characters" ("guild_id") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_wowaudit_characters_on_team_id_and_wowaudit_id" ON "wowaudit_characters" ("team_id", "wowaudit_id") /*application='CoBot'*/;
CREATE INDEX "index_wowaudit_characters_on_team_id" ON "wowaudit_characters" ("team_id") /*application='CoBot'*/;
CREATE INDEX "index_wowaudit_characters_on_wow_character_id" ON "wowaudit_characters" ("wow_character_id") /*application='CoBot'*/;
CREATE TABLE "schema_migrations" ("version" varchar NOT NULL PRIMARY KEY);
CREATE TABLE "ar_internal_metadata" ("key" varchar NOT NULL PRIMARY KEY, "value" varchar, "created_at" datetime(6) NOT NULL, "updated_at" datetime(6) NOT NULL);
CREATE TABLE "roster_posts" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "guild_id" bigint NOT NULL, "channel_id" bigint NOT NULL, "category_ids" text, "message_ids" text, "created_at" datetime(6) NOT NULL, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_34f9728c79"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
);
CREATE UNIQUE INDEX "index_roster_posts_on_guild_id_and_channel_id" ON "roster_posts" ("guild_id", "channel_id") /*application='CoBot'*/;
CREATE TABLE "teams" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "absence_response" text, "active" boolean DEFAULT TRUE NOT NULL, "apply_response" text, "closed_message" text, "collect_character" boolean DEFAULT TRUE NOT NULL, "created_at" datetime(6) NOT NULL, "current_needs" text, "date_and_time" text, "description" text, "emote" varchar, "guild_id" bigint NOT NULL, "last_review_digest_message_id" bigint, "last_review_digest_on" date, "name" varchar NOT NULL, "officer_role_id" bigint NOT NULL, "position" integer DEFAULT 0 NOT NULL, "progression" text, "recruiting" boolean DEFAULT TRUE NOT NULL, "region" varchar DEFAULT 'us' NOT NULL, "remind_ping" boolean DEFAULT TRUE NOT NULL, "requirements" text, "review_channel_id" bigint NOT NULL, "review_digest" boolean DEFAULT TRUE NOT NULL, "review_digest_after_days" integer DEFAULT 1 NOT NULL, "slug" varchar, "team_category_id" integer, "team_role_id" bigint NOT NULL, "team_type_id" integer, "updated_at" datetime(6) NOT NULL, "wowaudit_api_key" varchar, "wowaudit_team_name" varchar, "wowaudit_verified_at" datetime(6), "game" varchar DEFAULT 'retail' NOT NULL /*application='CoBot'*/, CONSTRAINT "fk_rails_4a2a791874"
FOREIGN KEY ("team_category_id")
  REFERENCES "team_categories" ("id")
, CONSTRAINT "fk_rails_d977896d3d"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_97b8bac050"
FOREIGN KEY ("team_type_id")
  REFERENCES "team_types" ("id")
);
CREATE UNIQUE INDEX "index_teams_on_guild_id_and_name" ON "teams" ("guild_id", "name") /*application='CoBot'*/;
CREATE UNIQUE INDEX "index_teams_on_guild_id_and_slug" ON "teams" ("guild_id", "slug") /*application='CoBot'*/;
CREATE INDEX "index_teams_on_guild_id" ON "teams" ("guild_id") /*application='CoBot'*/;
CREATE INDEX "index_teams_on_team_category_id" ON "teams" ("team_category_id") /*application='CoBot'*/;
CREATE INDEX "index_teams_on_team_type_id" ON "teams" ("team_type_id") /*application='CoBot'*/;
CREATE TABLE "team_categories" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "created_at" datetime(6) NOT NULL, "guild_id" bigint NOT NULL, "name" varchar NOT NULL, "position" integer DEFAULT 0 NOT NULL, "updated_at" datetime(6) NOT NULL, "about" text /*application='CoBot'*/, "proposals_enabled" boolean DEFAULT FALSE NOT NULL /*application='CoBot'*/, CONSTRAINT "fk_rails_4603541e4d"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
);
CREATE UNIQUE INDEX "index_team_categories_on_guild_id_and_name" ON "team_categories" ("guild_id", "name") /*application='CoBot'*/;
CREATE INDEX "index_team_categories_on_guild_id" ON "team_categories" ("guild_id") /*application='CoBot'*/;
CREATE TABLE "team_proposals" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "guild_id" bigint NOT NULL, "team_category_id" integer, "discord_user_id" bigint NOT NULL, "discord_username" varchar DEFAULT '' NOT NULL, "answers" text NOT NULL, "channel_id" bigint, "message_id" bigint, "created_at" datetime(6) NOT NULL, "updated_at" datetime(6) NOT NULL, CONSTRAINT "fk_rails_01cc22e453"
FOREIGN KEY ("guild_id")
  REFERENCES "guilds" ("id")
, CONSTRAINT "fk_rails_460b6f5d14"
FOREIGN KEY ("team_category_id")
  REFERENCES "team_categories" ("id")
 ON DELETE SET NULL);
CREATE INDEX "index_team_proposals_on_guild_id" ON "team_proposals" ("guild_id") /*application='CoBot'*/;
CREATE INDEX "index_team_proposals_on_team_category_id" ON "team_proposals" ("team_category_id") /*application='CoBot'*/;

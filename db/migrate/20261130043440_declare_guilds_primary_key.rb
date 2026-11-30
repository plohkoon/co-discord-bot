class DeclareGuildsPrimaryKey < ActiveRecord::Migration[8.1]
  # `guilds.id` has always been the primary key in intent (it's the Discord
  # snowflake, and ten tables declare foreign keys to it), but CreateGuilds
  # built the table with `id: false` and a unique index instead. Nothing in
  # SQLite's schema said `id` was the key: the model needed
  # `self.primary_key = :id`, and schema tooling outside Rails (Diesel, for the
  # Rust port) fell back to SQLite's hidden rowid.
  #
  # SQLite can't add a primary key to an existing table, so the table is
  # rebuilt: https://www.sqlite.org/lang_altertable.html#otheralter. The new
  # column is `bigint NOT NULL PRIMARY KEY`. It is not an alias for rowid
  # (only `INTEGER PRIMARY KEY` is) and not AUTOINCREMENT, since Discord
  # assigns the ids.
  #
  # Dropping a table that other tables reference needs foreign-key enforcement
  # off, and that pragma is ignored inside a transaction, so this migration
  # runs outside Rails' DDL transaction and opens its own inside
  # disable_referential_integrity. A foreign-key check runs before commit.
  disable_ddl_transaction!

  COLUMNS = %w[
    id created_at description events_channel_id important_log_channel_id invite_url
    log_channel_id name removed_at slug team_proposals_channel_id time_zone updated_at
  ].freeze

  def up
    rebuild_guilds(id: :bigint, default: nil)
  end

  # Back to the original shape: a plain column plus a unique index, which is
  # what let the foreign keys resolve before.
  def down
    rebuild_guilds(id: false) do |t|
      t.bigint :id, null: false
      t.index :id, unique: true
    end
  end

  private

  def rebuild_guilds(**key_options)
    connection.disable_referential_integrity do
      transaction do
        create_table :guilds_rebuild, **key_options do |t|
          yield t if block_given?
          t.datetime :created_at, null: false
          t.text :description
          t.bigint :events_channel_id
          t.bigint :important_log_channel_id
          t.string :invite_url
          t.bigint :log_channel_id
          t.string :name, default: "", null: false
          t.datetime :removed_at
          t.string :slug
          t.bigint :team_proposals_channel_id
          t.string :time_zone, default: "UTC", null: false
          t.datetime :updated_at, null: false
          t.index :slug, unique: true
        end

        columns = COLUMNS.map { |c| connection.quote_column_name(c) }.join(", ")
        execute "INSERT INTO guilds_rebuild (#{columns}) SELECT #{columns} FROM guilds"

        drop_table :guilds
        rename_table :guilds_rebuild, :guilds

        violations = select_rows("PRAGMA foreign_key_check")
        raise "foreign key violations after rebuilding guilds: #{violations.inspect}" if violations.any?
      end
    end
  end
end

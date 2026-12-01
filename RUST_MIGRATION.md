# CO Discord Bot — Rust Migration

## 1. Overview

This document describes the experimental migration of CO Discord Bot from Ruby on Rails to Rust.

The migration is an exploratory engineering project intended to evaluate Rust as a viable alternative to Rails for full-stack web application development. Although CO Discord Bot is the initial application being migrated, the architectural patterns, technology choices, and lessons learned should be applicable to future web applications.

The existing Rails application will remain operational and serve as the behavioural reference throughout the migration.

This is not an immediate replacement of the production application. Production cutover will occur only if the Rust implementation demonstrates sufficient functional parity, operational simplicity, and measurable resource efficiency.

## 2. Motivation

The primary motivations for this project are:

- Reduce the application's production memory footprint.
- Reduce infrastructure and hosting costs.
- Explore Rust as a general-purpose web application development platform.
- Establish reusable architectural patterns for future Rust applications.
- Understand the trade-offs between Rails' integrated framework and Rust's composable ecosystem.
- Improve compile-time guarantees around application behaviour, data structures, and external integrations.
- Evaluate whether a single Rust process can efficiently host a web server, background job system, and Discord gateway.

The project is not motivated by a fundamental deficiency in Rails. Rails remains a productive and capable framework. This experiment seeks to understand whether Rust provides sufficient advantages to justify its additional development complexity.

## 3. Current Application

The existing application consists of:

- Ruby on Rails 8.1.
- Puma.
- SQLite.
- Active Record.
- ERB templates.
- Hotwire, Turbo, and Stimulus.
- Tailwind CSS.
- Solid Queue.
- Solid Cache.
- Solid Cable.
- Discord gateway and REST integrations.
- Discord OAuth authentication.
- Battle.net OAuth and API integrations.
- Raider.IO integrations.
- Warcraft Logs integrations.
- WoWAudit integrations.

The application currently runs on Fly.io using a single machine configured with 1 GiB of memory and one CPU.

Puma supervises the Discord gateway child process and Solid Queue processes. SQLite databases are stored on a persistent volume mounted at `/data`.

The application is a community management platform with functionality spanning guild management, team recruitment, memberships, absence tracking, character data, role rewards, event management, and external game service integrations.

## 4. Goals and Non-Goals

### 4.1 Goals

- Achieve functional parity with the existing application.
- Preserve existing application data.
- Retain SQLite as the primary database.
- Establish a modular, domain-oriented Rust architecture.
- Run the web server, Discord gateway, scheduler, and background workers within a single Rust process.
- Retain the full React ecosystem through Inertia.
- Support persistent, delayed, and recurring background jobs.
- Preserve existing authorization and guild isolation guarantees.
- Reduce production memory requirements substantially.
- Establish development conventions applicable to future Rust applications.

### 4.2 Non-Goals

- Reimplementing Ruby on Rails as a Rust framework.
- Introducing microservices.
- Introducing Kubernetes or distributed infrastructure.
- Achieving five-nines availability.
- Replacing SQLite with PostgreSQL without a demonstrated requirement.
- Rewriting the frontend in Rust or WebAssembly.
- Introducing Redis solely to support background jobs or caching.
- Creating abstractions for hypothetical future requirements.
- Maintaining permanent compatibility with Rails internals after production cutover.
- Preserving existing Ruby implementation details where equivalent behaviour can be achieved more naturally in Rust.

## 5. Proposed Technology Stack

| Responsibility | Technology |
|---|---|
| Language | Rust, Edition 2024 |
| Build and dependency management | Cargo |
| Async runtime | Tokio |
| HTTP framework | Axum |
| HTTP middleware | Tower and Tower HTTP |
| Database | SQLite |
| ORM and query builder | Diesel |
| Database connection pooling | r2d2 |
| Background jobs | **Decided:** hand-rolled on Diesel (`crates/jobs`); Apalis evaluated, not adopted (§14) |
| Recurring scheduling | **Decided:** croner expressions, enqueued with a per-fire-time idempotency key |
| Discord gateway | **Decided:** twilight (`twilight-gateway`, `-http`, `-model`); Serenity evaluated (§12) |
| Discord commands | **Decided:** twilight-util builders and an in-crate router; Poise needs Serenity |
| External HTTP requests | Reqwest |
| Serialization | Serde |
| Frontend transport | Inertia.js |
| Axum Inertia adapter | axum-inertia, subject to evaluation |
| Frontend | React and TypeScript |
| Frontend build system | Vite |
| JavaScript package management | Bun |
| Styling | Tailwind CSS |
| UI components | shadcn/ui, where useful |
| TypeScript type generation | ts-rs or Specta |
| Authentication | OAuth2 and server-side sessions |
| Session middleware | tower-sessions or equivalent |
| Date and time handling | Chrono and chrono-tz |
| Validation | Garde or explicit domain validation |
| Application errors | thiserror |
| Executable-level errors | anyhow |
| Logging and instrumentation | tracing |
| Development commands | Just |
| Deployment | Docker and Fly.io |

These choices are initial architectural decisions rather than immutable requirements. Dependencies must be evaluated for compatibility, maintenance, correctness, and resource consumption before being adopted.

## 6. Repository Strategy

The Rust implementation will be developed within the existing repository.

The Rails application will remain in its current location. Rust-specific files will be introduced alongside it without modifying existing production deployment behaviour.

```text
co-discord-bot/
├── app/                         # Existing Rails application
├── bin/
├── config/
├── db/
├── lib/
├── test/
├── Gemfile
├── Gemfile.lock
├── Dockerfile
├── fly.toml
├── AGENTS.md
│
├── RUST_MIGRATION.md
├── Cargo.toml
├── Cargo.lock
├── diesel.toml
├── Dockerfile.rust
├── fly.rust.toml
├── .env.rust.example
├── Justfile
│
├── crates/
│   ├── app/
│   ├── core/
│   ├── web/
│   ├── jobs/
│   ├── discord/
│   └── integrations/
│
├── frontend/
├── migrations/
└── storage/
```

The existing Rails implementation is the behavioural specification during the migration.

Where possible, existing Rails tests should be used to identify expected behaviour, edge cases, and authorization requirements.

Rust development must not interfere with the existing Rails application, its production deployment, or its database migration process.

## 7. Application Architecture

### 7.1 Modular Monolith

The application will use a modular monolith architecture.

Individual architectural responsibilities will be separated into Cargo workspace packages. These packages will be compiled together into a single executable.

Crate boundaries are compile-time architectural boundaries, not network or process boundaries.

Internal communication should use ordinary Rust function calls, shared services, and explicitly defined interfaces. Internal HTTP or RPC communication is unnecessary.

### 7.2 Crate Responsibilities

| Package | Responsibility |
|---|---|
| `co-bot` | Executable and application composition |
| `co-core` | Domain models, repositories, services, business rules |
| `co-web` | Axum routes, controllers, middleware, authentication, Inertia |
| `co-jobs` | Persistent job execution and scheduling |
| `co-discord` | Discord gateway, commands, events, and interactions |
| `co-integrations` | External API clients and infrastructure adapters |

### 7.3 Dependency Direction

```mermaid
graph TD
    App[co-bot] --> Web[co-web]
    App --> Jobs[co-jobs]
    App --> Discord[co-discord]
    App --> Integrations[co-integrations]
    App --> Core[co-core]

    Web --> Core
    Jobs --> Core
    Discord --> Core
    Integrations --> Core
```

The core crate must not depend on the web, jobs, Discord gateway, or integrations crates.

Where core requires functionality implemented by another crate, it should define an interface that the external crate implements.

The executable crate is responsible for constructing concrete implementations and injecting them into the appropriate services.

Additional dependencies between adapter crates may be introduced when justified, provided they do not create circular dependencies or undermine the independence of the core application.

### 7.4 Runtime Architecture

The production executable will host multiple asynchronous subsystems:

```mermaid
graph TD
    subgraph Process[Single Rust Process]
        Runtime[Tokio Runtime]
        Runtime --> Web[Axum HTTP Server]
        Runtime --> Worker[Background Job Workers]
        Runtime --> Scheduler[Job Scheduler]
        Runtime --> Discord[Discord Gateway]

        Web --> Services[Application Services]
        Worker --> Services
        Discord --> Services

        Services --> Repositories[Diesel Repositories]
        Services --> Clients[External API Clients]
    end

    Repositories --> SQLite[(Application SQLite Database)]
    Worker --> Queue[(Persistent Job Storage)]
    Scheduler --> Queue
    Clients --> External[External Services]
```

Subsystems should share application services, connection pools, configuration, and HTTP clients where appropriate.

Long-running subsystems should be explicitly supervised. Unexpected termination of a critical subsystem should cause the application to shut down or restart rather than silently continuing in a partially operational state.

Process-level failure and restart are acceptable for this application's availability requirements.

Graceful shutdown should nevertheless be supported for deployments and routine restarts.

The architecture may eventually support running individual subsystems independently, but separate processes are not required for the initial implementation.

## 8. Core Application Design

### 8.1 Domain-Oriented Organization

Application code should be organized primarily by business domain rather than technical layer.

Prefer:

```text
teams/
├── model.rs
├── repository.rs
├── service.rs
└── mod.rs
```

Over:

```text
models/team.rs
repositories/team.rs
services/team.rs
```

This keeps related business behaviour together and allows modules to expose deliberate public interfaces.

The proposed core structure is:

```text
crates/core/src/
├── lib.rs
├── database.rs
├── schema.rs
├── error.rs
├── ports/
│   ├── mod.rs
│   ├── discord.rs
│   ├── jobs.rs
│   └── character_data.rs
├── users/
├── guilds/
├── teams/
├── applications/
├── memberships/
├── absences/
├── guild_events/
├── role_rewards/
├── rosters/
├── battle_net_accounts/
└── wow/
    ├── characters/
    ├── achievements/
    ├── professions/
    ├── recipes/
    ├── mythic_plus/
    ├── pvp/
    ├── raids/
    └── token_prices/
```

This structure is illustrative. Modules should be introduced as functionality is migrated rather than creating empty scaffolding for every domain.

### 8.2 Models

Models represent application entities and domain concepts.

Models may contain:

- Persistent fields.
- Diesel mapping annotations.
- Domain-specific enums.
- Entity-level validation.
- Derived properties.
- Business predicates.
- State transition rules.

Models should not:

- Acquire database connections.
- Perform external HTTP requests.
- Enqueue background jobs.
- Depend on Axum or Discord gateway types.
- Implicitly perform external side effects.

Unlike Active Record models, Rust models should not act as the primary database query interface.

For this project, using Diesel-derived models directly within the core crate is acceptable. Separate persistence and domain representations should only be introduced when they provide a concrete benefit.

### 8.3 Repositories

Repositories encapsulate database queries and persistence operations.

They should be responsible for:

- Constructing Diesel queries.
- Loading entities.
- Creating and updating records.
- Applying database-level filters.
- Implementing reusable query patterns.
- Performing joins and projections.
- Translating database errors where appropriate.

Repositories should generally accept a database connection rather than independently acquiring one.

This allows application services to coordinate multiple repositories within a single transaction.

```rust
impl TeamRepository {
    pub fn find(
        conn: &mut SqliteConnection,
        guild_id: i64,
        team_id: i64,
    ) -> QueryResult<Option<Team>> {
        use crate::schema::teams::dsl::*;

        teams
            .filter(guild_id.eq(guild_id))
            .filter(id.eq(team_id))
            .select(Team::as_select())
            .first(conn)
            .optional()
    }
}
```

The example illustrates the intended repository interface. Implementations must avoid identifier shadowing between Diesel columns and function arguments.

Repositories may be implemented as stateless structs with associated functions or as module-level functions.

A repository trait is not required for every model. Introduce repository interfaces when an actual architectural or testing requirement justifies them.

### 8.4 Services

Services coordinate application use cases.

They are responsible for:

- Business workflows involving multiple entities.
- Transaction boundaries.
- Authorization-sensitive operations.
- State transitions.
- Coordination between repositories.
- Scheduling background work.
- Coordinating external side effects.

Examples of existing Rails services and their intended Rust equivalents:

| Rails | Rust |
|---|---|
| `Applications::Submit` | `applications::services::submit` |
| `Applications::Decide` | `applications::services::decide` |
| `Applications::Pause` | `applications::services::pause` |
| `Memberships::Activate` | `memberships::services::activate` |
| `Memberships::Archive` | `memberships::services::archive` |
| `Absences::Create` | `absences::services::create` |
| `Absences::Cancel` | `absences::services::cancel` |
| `RoleRewards::Evaluate` | `role_rewards::services::evaluate` |
| `Teams::Delete` | `teams::services::delete` |

Services must be usable independently of the transport that invokes them.

For example, accepting a team application through the web dashboard and accepting it through a Discord interaction should invoke the same underlying application workflow.

### 8.5 Controllers

Controllers belong to the web crate.

They should be responsible for:

- Extracting request parameters.
- Resolving the authenticated user.
- Resolving and authorizing the requested guild.
- Validating transport-level input.
- Invoking application services.
- Constructing Inertia responses.
- Returning redirects and HTTP errors.

Controllers should not implement substantial business logic.

Discord command handlers and background job handlers should follow equivalent conventions for their respective transports.

### 8.6 Dependency Inversion

Core should define interfaces for infrastructure capabilities that it requires.

Examples include:

- Sending Discord notifications.
- Managing Discord roles.
- Scheduling background jobs.
- Retrieving external character data.

Concrete implementations belong in the appropriate adapter crate.

Dependency injection should use ordinary Rust constructors and explicit shared state.

Trait objects such as `Arc<dyn SomeInterface>` are appropriate where runtime polymorphism simplifies application composition.

A general-purpose dependency injection container is not required.

### 8.7 Abstraction Guidelines

Do not introduce an abstraction solely because an equivalent abstraction exists in Rails.

Prefer straightforward implementations until a meaningful boundary emerges.

Avoid:

- Generic CRUD repositories.
- Universal base service traits.
- Custom ORM abstractions.
- Automatic model lifecycle callbacks.
- Reflection-driven application architecture.
- Generic event buses without concrete requirements.
- Excessive crate fragmentation.

The guiding principle is:

> Models know the rules. Repositories know the database. Services know the workflows. Controllers know the transport.

## 9. Database Architecture

### 9.1 SQLite

SQLite will remain the primary database.

There is no demonstrated requirement to introduce a separately hosted database server.

Retaining SQLite preserves the application's existing operational simplicity and supports the objective of reducing infrastructure costs.

### 9.2 Existing Schema

The Rust implementation should initially operate against a copy of the existing Rails database.

Diesel's schema generation should be used to derive Rust table definitions from the actual SQLite schema.

Rails remains authoritative for application schema migrations during the exploratory phase.

The Rust implementation must not independently modify the production schema until migration ownership has been explicitly transferred.

### 9.3 Database Compatibility Audit

The following areas require particular attention:

- Discord snowflake identifiers and 64-bit integer mappings.
- Rails integer-backed enums.
- Rails timestamp and date representations.
- Nullable fields.
- Serialized text fields.
- Decimal Warcraft Logs statistics.
- Partial unique indexes.
- Foreign key constraints.
- Rails-generated defaults.
- Tables without conventional primary keys.
- Encrypted or otherwise specially encoded attributes.
- Existing database collation and uniqueness semantics.

The `guilds` table originally had no declared primary key (Rails `id: false` plus a unique index on `id`), so Diesel fell back to SQLite's `rowid`. Fixed at the source by migration `20261130043440_declare_guilds_primary_key` (PR #71): `id` is now `bigint NOT NULL PRIMARY KEY`, and Diesel generates `guilds (id)` and the `joinable!` entries for every foreign key to it.

Discord identifiers must be serialized as strings when passed to JavaScript to avoid precision loss.

### 9.4 Connection Management

Diesel's SQLite connection interface is synchronous.

Database operations must not block Tokio's asynchronous executor threads.

The initial implementation should use:

- A small r2d2 connection pool.
- `tokio::task::spawn_blocking` for synchronous database operations.
- A shared helper to encapsulate connection acquisition and blocking execution.

The pool should be tuned for the application's actual workload rather than configured for unnecessarily high concurrency.

SQLite connections should be configured appropriately for:

- WAL journaling.
- Foreign key enforcement.
- Busy timeouts.
- Transaction behaviour.

Connection-specific settings must be applied to every pooled connection where required.

### 9.5 Transactions

Application services own transaction boundaries.

Related database mutations must execute atomically where required.

SQLite permits concurrent readers but serializes writers. Workflows that read and subsequently modify shared state must account for this behaviour.

Database transactions should not remain open while waiting for external HTTP requests.

External side effects should use durable, retryable workflows where necessary.

### 9.6 Background Job Storage

The existing application uses a separate Solid Queue database.

The Rust implementation is not required to reproduce the Solid Queue schema or consume its serialized jobs directly.

The initial job storage design should evaluate:

- A separate SQLite database for job execution.
- Job storage within the primary SQLite database.
- A transactional outbox where application mutations and job scheduling must be atomic.

The final choice must account for durability, SQLite contention, transaction guarantees, and operational simplicity.

**Decided (2026-11-30): a separate SQLite file**, `storage/rust_jobs.sqlite3` (`JOBS_DATABASE_URL`), with one `jobs` table migrated by the Rust app on startup (`crates/jobs/migrations`). Reasons:

- Job bookkeeping (claim, retry, complete) never queues behind application writes for SQLite's single writer lock, and vice versa.
- The application database stays Rails-owned until cutover (§25); a jobs table in it would need a Rails migration for a Rust-only concern.
- It matches the Rails app today, where Solid Queue has its own database too.

The cost is the same one Rails pays: enqueueing isn't atomic with the application write that prompted it. Jobs are at-least-once anyway (§14.5); where a lost enqueue would matter, reconcile from application records (as `Applications::Timeline` effectively does) rather than reach for an outbox.

### 9.7 Database Isolation During Development

Rails and Rust should initially use separate development databases.

Example:

```text
storage/
├── development.sqlite3
├── development_queue.sqlite3
├── rust_development.sqlite3
└── rust_jobs.sqlite3
```

Database copies must be created using SQLite's backup mechanism or another consistent snapshot method.

Live SQLite databases must not be copied blindly while WAL transactions may be outstanding.

Production-derived data must not be committed to the repository.

## 10. Web Architecture

### 10.1 Routing

Axum routers should be composed by domain and access boundary.

```text
crates/web/src/
├── lib.rs
├── router.rs
├── state.rs
├── inertia.rs
├── error.rs
├── middleware/
├── extractors/
├── auth/
├── dashboard/
├── account/
├── admin/
├── guilds/
├── teams/
├── memberships/
├── applications/
├── absences/
├── role_rewards/
└── public/
```

The top-level router should preserve the existing application's broad URL structure.

```rust
Router::new()
    .route("/up", get(health))
    .merge(dashboard::routes())
    .merge(auth::routes())
    .nest("/account", account::routes())
    .nest("/admin", admin::routes())
    .nest("/guilds", guilds::routes())
    .nest("/apply", public::routes())
    .with_state(state)
```

Nested routers should own their relative routes and applicable middleware.

Existing externally shared URLs, particularly public team application links, should remain compatible wherever possible.

### 10.2 Authentication

Discord OAuth remains the primary authentication mechanism.

The Rust implementation must support:

- OAuth authorization initiation.
- Callback processing.
- OAuth state verification.
- Session creation.
- Session expiration.
- Logout.
- Return-to behaviour.
- Secure session cookies.
- Appropriate CSRF protection.
- Session rotation following authentication.

PKCE should be used where supported by the OAuth provider.

Battle.net OAuth should remain a separate account-linking workflow.

Existing Rails sessions do not need to remain valid following production cutover. Reauthentication is acceptable.

### 10.3 Authorization

Authorization is a critical migration requirement.

The existing `GuildScoping` and `GuildScoped` patterns must be translated into explicit Rust authorization and persistence boundaries.

Potential Axum extractors include:

```text
CurrentUser
CurrentGuild
AdminUser
GuildManager
TeamOfficer
```

These names represent potential authorization interfaces rather than mandatory individual types.

Guild-scoped repository operations should require a guild identifier or an authorized guild context where appropriate.

Authorization must not depend solely on frontend visibility or controller routing.

Public recruitment pages require a distinct access policy because prospective applicants may not yet be members of the relevant Discord guild.

Cross-guild access prevention must be explicitly tested.

### 10.4 Error Handling

Application errors should be represented by typed Rust errors.

The web crate should translate these errors into appropriate HTTP and Inertia responses.

Error categories should distinguish:

- Authentication failures.
- Authorization failures.
- Missing resources.
- Validation failures.
- Conflicting state.
- Database failures.
- External integration failures.
- Unexpected internal errors.

Internal implementation details and secrets must not be exposed in HTTP error responses.

## 11. Frontend Architecture

### 11.1 Inertia and React

The frontend will use Inertia.js with React and TypeScript.

The intent is to experiment with the backend architecture while retaining access to the established React ecosystem.

The project will not use a Rust-native frontend framework as part of this migration.

The existing ERB views will be migrated into React page components. Existing Tailwind styling, visual conventions, and interaction patterns should be reused where practical.

### 11.2 Directory Structure

```text
frontend/
├── package.json
├── bun.lock
├── vite.config.ts
├── tsconfig.json
└── src/
    ├── app.tsx
    ├── app.css
    ├── components/
    │   └── ui/
    ├── layouts/
    │   ├── application.tsx
    │   ├── guild.tsx
    │   ├── admin.tsx
    │   └── public.tsx
    ├── pages/
    │   ├── dashboard/
    │   ├── auth/
    │   ├── account/
    │   ├── guilds/
    │   ├── teams/
    │   ├── memberships/
    │   ├── admin/
    │   └── public/
    ├── hooks/
    ├── lib/
    └── types/
        └── generated/
```

### 11.3 Page Props

Controllers should construct explicit page-specific data structures rather than indiscriminately serializing database models.

Page props should expose only the information required by the frontend.

Where practical, TypeScript definitions should be generated from Rust response structures.

Database models containing internal configuration, credentials, or sensitive fields must not be serialized directly into page props.

### 11.4 Inertia Adapter Evaluation

The selected Axum Inertia adapter must be evaluated for:

- Initial HTML document rendering.
- Inertia navigation requests.
- Redirect semantics.
- Validation errors.
- Shared props.
- Flash messages.
- Asset versioning.
- Partial reloads.
- Deferred props, where required.
- Integration with authentication and CSRF middleware.
- Compatibility with the selected React Inertia client.
- Server-side rendering support.

The adapter must not be assumed to provide Rails-equivalent behaviour without verification.

### 11.5 Server-Side Rendering

React server-side rendering should be evaluated separately from the initial Inertia implementation.

Inertia does not require SSR to function.

Conventional React SSR may introduce a separate JavaScript runtime and additional memory consumption. This could undermine the primary resource-efficiency objective of the migration.

The initial implementation may use client-rendered Inertia pages.

SSR should subsequently be benchmarked and introduced where its benefits justify the additional operational cost, particularly for publicly accessible recruitment pages.

### 11.6 Real-Time Functionality

Existing Turbo Streams, Action Cable, and Stimulus behaviour should be audited before replacement.

Depending on the actual requirement, equivalent functionality may use:

- Ordinary Inertia navigation.
- Partial page reloads.
- Polling.
- Server-sent events.
- WebSockets.

A general-purpose Action Cable replacement is not required unless the application demonstrates a need for one.

## 12. Discord Architecture

### 12.1 Gateway

The Discord gateway will run as a long-lived asynchronous subsystem within the application process.

**Decided (2026-11-30): twilight**, not Serenity. Serenity was the proposal, but twilight fits the constraints in this section better:

- **REST without the gateway (§12.3).** `twilight-http` is a standalone client with its own per-route rate limiter, so web handlers and jobs share one `Arc<Client>` whether or not this process runs a gateway session. Its `proxy` setting points it at a fake server in tests, which the integrations rule (§13) asks for.
- **No cache unless asked for (§12.4).** twilight's cache is a separate crate that isn't used, and the gateway skips parsing events outside a wanted set. Serenity's cache is on by default and most of its API assumes it.
- **Raw-payload escape hatches.** The Rails bot drops to raw payloads for scheduled events and Components V2. twilight's models cover both, and its request builders are thin over Discord's JSON.

Poise is Serenity-only, so commands use twilight-util's builders and a small router in `crates/discord/src/commands`, mirroring the Rails registry: a module per command, one definitions list, dispatch by name. Registration happens on `GUILD_CREATE`, per guild, replacing the application's whole command list (so removed commands are pruned).

```text
crates/discord/src/
├── lib.rs
├── bot.rs
├── state.rs
├── commands/
├── interactions/
│   ├── buttons.rs
│   ├── modals.rs
│   └── select_menus.rs
└── events/
    ├── guilds.rs
    ├── members.rs
    └── scheduled_events.rs
```

### 12.2 Responsibilities

The Discord gateway crate should handle:

- Gateway connections.
- Slash command registration.
- Command parameter extraction.
- Interaction acknowledgement.
- Buttons and select menus.
- Modals.
- Gateway events.
- Discord-specific response formatting.

It should delegate business workflows to core application services.

### 12.3 REST Client Separation

The Discord REST client is distinct from the Discord gateway.

Web controllers and background jobs may need to perform Discord operations without interacting with the gateway.

Shared REST functionality belongs in the integrations crate.

### 12.4 Memory Considerations

Discord gateway caches, enabled intents, event subscriptions, and retained guild state may materially affect memory consumption.

Only required gateway intents and cache functionality should be enabled.

Cache configuration should be evaluated using representative production guild sizes and workloads.

### 12.5 Development Isolation

The Rust implementation should use a separate Discord test application and bot during development.

The Rails and Rust implementations must not concurrently process production Discord events or execute duplicate production side effects.

## 13. External Integrations

External API clients will reside in the integrations crate.

```text
crates/integrations/src/
├── lib.rs
├── discord/
├── battle_net/
├── raider_io/
├── warcraft_logs/
└── wow_audit/
```

Integration clients should be responsible for:

- HTTP request construction.
- Authentication.
- OAuth token acquisition and refresh.
- Response deserialization.
- Pagination.
- Rate limiting.
- Timeout configuration.
- External API error translation.
- Provider-specific data structures.

Application services should be responsible for:

- Deciding when data should be refreshed.
- Persisting external data.
- Evaluating role reward eligibility.
- Updating application state.
- Coordinating follow-up actions.

HTTP clients and connection pools should be reused where appropriate.

Retries must distinguish between transient failures and permanent failures. Non-idempotent external operations must not be retried blindly.

**Implemented (2026-11-30): the client foundation** in `crates/integrations`. Discord REST is `twilight-http` (§12.3). The four WoW services share one `reqwest` client, which uses the same rustls + ring backend as twilight rather than reqwest's default aws-lc-rs.

- **One error type, `ApiError`, sorted by what to do next:**
  - `NotFound`, `Unauthorized`, `RateLimited { retry_after }` and `Unsupported`.
  - `Unavailable`: 5xx, timeouts and connection failures. Transient.
  - `Rejected`: other 4xx and unparseable bodies. Permanent.
  - `NotConfigured`.

  Jobs convert with `.map_err(JobError::api)`, which retries only transient errors.
- **Service quirks are absorbed in the clients:**
  - Raider.io's 400 is read by message: "could not find" is `NotFound`, "unsupported" is `Unsupported`.
  - Warcraft Logs reports errors inside an HTTP 200. Points exhaustion is `RateLimited`; a null character is `NotFound`.
  - wowaudit takes a bare per-team key, with no `Bearer`.
- **Tokens:** Blizzard and Warcraft Logs client-credentials tokens are cached in memory, at most an hour as in Rails, and shared by every caller. A refused token is replaced and the call retried once. Rails keeps these in Solid Cache only because it runs three processes.
- **No secrets in output:**
  - Error messages never contain URLs. Raider.io's key rides in the query string, and reqwest's error text includes the URL; a test confirms the key leaked before the fix.
  - Credential types redact themselves in `Debug`.
- **Base URLs** are config fields, so every test runs against a local fake server.
- **Each client has one typed lookup** (`character_profile`, `token_price`, `character_zone_rankings`, `rate_limit`, `characters`/`team`) plus a generic `get`/`query` for the rest.
- **Live check:** `cargo run -p co-integrations --example probe` exercises the live APIs with your own credentials. The Battle.net token price and the Warcraft Logs rate limit were verified against the live APIs on 2026-11-30.
- **Not yet built:**
  - Battle.net's user-token half (account linking).
  - Client-side rate limiting. Rails has none either; sweeps batch instead.

## 14. Background Jobs

### 14.1 Requirements

The background job implementation must support:

- Persistent jobs.
- Immediate execution.
- Delayed execution.
- Recurring execution.
- Retry policies.
- Failure tracking.
- Job cancellation where required.
- Bounded concurrency.
- Recovery following process restart.
- Operational visibility.

Apalis is the initial candidate but must be evaluated against these requirements.

**Decided (2026-11-30): hand-rolled on Diesel** (`crates/jobs`, about 1,000 lines including doc comments, plus tests), not Apalis. `apalis-sqlite` 1.2 does coexist with Diesel (both link `libsqlite3-sys` 0.40), so this isn't forced. But Apalis would bring a second SQL stack (sqlx: 160 more crates in the lockfile) with its own pool and its own schema, and the requirements above are small. Each one maps onto something in the crate:

| Requirement | How |
|---|---|
| Persistent, immediate, delayed | One `jobs` row per job; `run_at` is the timer |
| Recurring | `Schedule` enqueues at each cron fire time with key `recurring:<name>:<time>`; the unique index makes a duplicate enqueue a no-op |
| Retry policies | `JobError::Retry` (any `?` error) backs off 5s, 20s, 80s, … capped at 1h until `MAX_ATTEMPTS`; `JobError::Fail` stops at once |
| Failure tracking | `status = 'failed'` with `last_error`; failed rows are never pruned |
| Cancellation | `Queue::cancel` (pending jobs only) |
| Bounded concurrency | A semaphore of `JOB_CONCURRENCY` slots |
| Recovery after restart | Rows left `running` by a crash go back to `pending` at startup (the attempt counts); at shutdown, jobs still running after the drain timeout go back without using an attempt |
| Visibility | A plain table: `just jobs`, or any `sqlite3` query |

A panic or a timeout fails only that attempt. An unknown `kind` (say, a job removed in a deploy) or undeserialisable arguments fail permanently instead of looping.

**Apalis comparison (2026-11-30).** To test the decision, the crate was rebuilt on apalis 1.3 + apalis-sqlite 1.2 + apalis-cron 1.2 behind the same interface. It's on branch `experiment/jobs-apalis`, with the behaviour tests ported scenario by scenario. Measured on the same machine, release builds, gateway off:

| | Hand-rolled | Apalis |
|---|---|---|
| Binary | 13.96 MB | 15.20 MB |
| RSS idle / after 500 page loads | 11.7 / 12.1 MB | 14.4 / 14.7 MB |
| Idle CPU over 60 s | 0 ms | 50 ms (about 1 query/s per job kind) |
| `co-bot` dependency crates | 170 | 245 |
| Clean build, release / debug | 126 s / 48 s | 137 s / 57 s |
| 5,000 no-op jobs (`examples/bench.rs`) | ~1,580/s, 11–12 MB peak | ~520/s, 14–16 MB peak |
| Code owned, excluding comments | ~750 lines | ~290 lines of glue and workarounds |

The size and speed differences are small. The decision came from behaviour.

Four Apalis problems needed workarounds before it worked at all:

- A restart within a minute, even a graceful one, fails with `WORKER_ALREADY_EXISTS`. Fixed with unique per-process worker names, which then accumulate in `Workers` forever.
- Scheduled jobs wait for the 30-second heartbeat. Fixed with `poll_with_interval`, which is where the idle polling comes from.
- Its timeout and panic layers leave the task `Running` forever. Fixed by handling both inside the handler.
- A transient `database is locked` ends the whole Monitor. Fixed with `should_restart`.

Five gaps remained even with the workarounds:

- Retries are immediate, with no backoff.
- A crash-interrupted job waits 60.3 s for orphan recovery.
- Vacuum deletes failed jobs along with finished ones.
- apalis-cron ticks carry no idempotency key, so two schedulers enqueue each run twice.
- One undecodable row (say, a job whose arguments changed shape in a deploy) strands the batch fetched with it.

Hand-rolled kept.

### 14.2 Job Organization

```text
crates/jobs/src/
├── lib.rs
├── worker.rs
├── queue.rs
├── scheduler.rs
├── applications/
├── absences/
├── guild_events/
├── memberships/
├── role_rewards/
└── wow/
```

Job handlers should primarily deserialize their arguments and invoke application services.

Business logic should not become duplicated between synchronous workflows and background jobs.

### 14.3 Recurring Jobs

The existing recurring schedule should serve as the initial specification.

| Job | Schedule |
|---|---|
| Application review digest sweep | Hourly, minute 5 |
| WoW character sweep | Hourly, minute 20 |
| WoW token price | Hourly, minute 40 |
| Role reward sweep | Hourly, minute 50 |
| WoWAudit roster synchronization | Daily, 05:00 |
| PvP reference synchronization | Daily, 06:00 |
| Raider.IO cutoff synchronization | Daily, 06:30 |
| WoW recipe catalog synchronization | Daily, 07:30 |
| Raider.IO static data | Sunday, 04:00 |
| Warcraft Logs zones | Sunday, 04:30 |
| WoW achievements sweep | Sunday, 07:00 |

The timezone semantics of these schedules must be verified against the Rails configuration.

Queue maintenance should be implemented according to the requirements of the selected Rust job framework rather than copying Solid Queue-specific maintenance jobs.

### 14.4 Delayed Jobs

Absence digests and other time-sensitive workflows require persistent scheduled execution.

Scheduled work must survive process restarts.

A scheduler that only maintains timers in memory is insufficient.

### 14.5 Delivery Semantics

Background jobs should generally be designed for at-least-once execution.

Handlers must tolerate duplicate execution where practical.

Use database constraints, idempotency keys, recorded external message identifiers, and explicit state transitions to prevent duplicate effects.

Exactly-once external side effects must not be assumed.

### 14.6 Existing Queue Migration

Existing Solid Queue jobs will require an explicit production cutover strategy.

Possible approaches include:

- Draining pending jobs before cutover.
- Reconstructing scheduled jobs from application records.
- Translating specific pending job payloads.
- Re-running reconciliation workflows.

The appropriate strategy should be selected individually for each job category.

Pending absence digests, application reminders, and event-related jobs must not be silently lost.

## 15. Configuration and Secrets

Configuration should be loaded centrally during application startup.

Configuration structures should be typed and validated before subsystems are started.

Existing environment variable names should be retained where practical.

The Rust implementation should introduce a separate `.env.rust.example` documenting required configuration.

Secrets must not be:

- Committed to source control.
- Included in logs.
- Exposed through Inertia props.
- Included in ordinary error responses.
- Embedded into frontend build artifacts.

Production secrets should continue to be managed through Fly.io.

## 16. Observability and Operations

The application should use structured logging through `tracing`.

Logs should include relevant context such as:

- Request identifiers.
- Guild identifiers.
- Job identifiers.
- External integration names.
- Workflow names.
- Execution duration.
- Error categories.

The existing `/up` endpoint should be preserved.

Operational visibility should include:

- Application uptime.
- Discord gateway connection state.
- Background worker state.
- Queue depth.
- Failed jobs.
- External API failures.
- Database contention.
- Memory consumption.

The existing Rails admin job interface and model browser should be evaluated for functional parity.

A complete recreation of the existing administration tooling is not required before the initial architectural proof of concept.

## 17. Development Environment

### 17.1 Workspace Initialization

From the existing repository root:

```bash
git switch -c experiment/rust

mkdir -p crates

cargo new crates/app \
    --bin --name co-bot --vcs none

cargo new crates/core \
    --lib --name co-core --vcs none

cargo new crates/web \
    --lib --name co-web --vcs none

cargo new crates/jobs \
    --lib --name co-jobs --vcs none

cargo new crates/discord \
    --lib --name co-discord --vcs none

cargo new crates/integrations \
    --lib --name co-integrations --vcs none

bun create vite frontend --template react-ts
```

### 17.2 Initial Workspace Manifest

```toml
[workspace]
resolver = "3"
members = ["crates/*"]
default-members = ["crates/app"]

[workspace.package]
version = "0.1.0"
edition = "2024"
publish = false

[workspace.dependencies]
co-core = { path = "crates/core" }
co-web = { path = "crates/web" }
co-jobs = { path = "crates/jobs" }
co-discord = { path = "crates/discord" }
co-integrations = { path = "crates/integrations" }

tokio = { version = "1", features = ["full"] }

axum = "0.8"
tower = "0.5"
tower-http = { version = "0.6", features = [
    "fs",
    "trace",
    "compression-gzip",
] }

diesel = { version = "2", features = [
    "sqlite",
    "r2d2",
    "chrono",
    "returning_clauses_for_sqlite_3_35",
] }

serde = { version = "1", features = ["derive"] }
serde_json = "1"

chrono = { version = "0.4", features = ["serde"] }
chrono-tz = "0.10"

thiserror = "2"
anyhow = "1"

tracing = "0.1"
tracing-subscriber = { version = "0.3", features = [
    "env-filter",
] }

dotenvy = "0.15"
```

Individual packages should inherit workspace metadata and declare only the dependencies they require.

Dependencies should be introduced incrementally rather than installing the entire proposed stack immediately.

The versions above are initial constraints and must be verified against the actual dependency graph.

### 17.3 Schema Initialization

Install the Diesel CLI:

```bash
cargo install diesel_cli \
    --no-default-features \
    --features sqlite \
    --locked
```

Create a consistent development database copy:

```bash
sqlite3 storage/development.sqlite3 \
    ".backup storage/rust_development.sqlite3"
```

Generate the Diesel schema:

```bash
DATABASE_URL=storage/rust_development.sqlite3 \
    diesel print-schema \
    > crates/core/src/schema.rs
```

Review the generated schema before implementing models.

### 17.4 Development Commands

The project should provide a consistent development interface through a Justfile.

Suggested commands:

```text
just rails
just rust
just frontend
just check
just test
just test-rails
just test-rust
just lint
just format
just schema
just build
just benchmark
```

Rails and Rust should use different development ports.

| Service | Port |
|---|---|
| Rails | 3000 |
| Rust | 3001 |
| Vite | 5173 |

## 18. Testing Strategy

### 18.1 Behavioural Parity

Existing Rails tests should be treated as a source of application requirements.

The objective is behavioural parity rather than line-by-line translation.

Where possible, equivalent inputs should produce equivalent application state and externally observable behaviour.

### 18.2 Test Categories

**Domain tests**

Test business rules, validation, derived properties, and state transitions without external infrastructure.

**Repository tests**

Test Diesel queries, constraints, joins, and persistence using real SQLite databases.

**Service tests**

Test complete application workflows, transaction boundaries, authorization, and coordination of side effects.

**HTTP tests**

Test Axum routing, authentication, authorization, Inertia responses, validation, and redirects.

**Discord tests**

Test command handling, interaction responses, and event-driven workflows using mocked or controlled infrastructure.

**Integration tests**

Test external API clients against representative recorded or synthetic responses.

**Job tests**

Test persistence, delayed execution, retries, restart recovery, duplicate execution, and failure handling.

### 18.3 Security Regression Tests

Particular emphasis should be placed on:

- Cross-guild resource access.
- Unauthorized application decisions.
- Unauthorized membership modifications.
- Admin authorization.
- Public application access boundaries.
- OAuth state validation.
- Session handling.
- CSRF protection.
- Secret exposure.
- Duplicate job execution.
- Concurrent application state transitions.

## 19. Migration Roadmap

The migration should proceed through vertical slices rather than migrating every model, repository, and controller independently.

Each phase should establish a usable capability and validate the architecture.

### Phase 0 — Establish the Rails Baseline

- [ ] Record current production memory consumption.
- [ ] Record idle and active memory consumption.
- [ ] Record CPU utilization.
- [ ] Record representative endpoint latency.
- [ ] Record startup time.
- [ ] Record current infrastructure costs.
- [ ] Inventory existing application features.
- [ ] Inventory existing test coverage.
- [ ] Identify existing real-time frontend functionality.
- [ ] Identify existing cache requirements.
- [ ] Audit serialized and encrypted database fields.

**Success condition:** A documented baseline exists against which the Rust implementation can be evaluated.

### Phase 1 — Rust Foundation

- [x] Initialize the Cargo workspace.
- [x] Establish crate boundaries.
- [x] Configure application startup.
- [x] Configure structured logging.
- [x] Configure environment loading.
- [x] Create a development database snapshot.
- [x] Generate the Diesel schema.
- [x] Implement database connection pooling.
- [x] Implement asynchronous database execution helpers.
- [x] Implement the `/up` endpoint.
- [x] Establish frontend tooling.
- [x] Evaluate axum-inertia.
- [x] Render the first Inertia React page.
- [x] Record baseline Rust memory consumption.

**Success condition:** A Rust application can read the existing database and render an Inertia page without modifying the Rails implementation.

**Phase 1 findings (2026-11-29):**

- **Memory:** release build, web + SQLite pool only: **8.4 MB RSS idle, 8.5 MB after 500 database-backed page loads** (`just rss 500`). Binary 5 MB.
- **Inertia:** `axum-inertia` 0.9 was not adopted. It speaks the v2 wire format (page in a `data-page` attribute), but the current client is **Inertia v3**, which reads the page from `<script data-page="app" type="application/json">` and expects `flash`/`rescuedProps` on the page object. It also lacks shared props, flash and validation errors. Hand-rolled in `crates/web/src/inertia.rs` (~150 lines plus tests).
- **Schema generation needs two workarounds**, both in `just schema`: Diesel can't parse Rails' precision-qualified types (`datetime(6)`, `decimal(7,1)`), so the schema is generated from a type-normalised, schema-only copy. (`guilds` also lacked a declared primary key, which needed a second rewrite; PR #71 fixed that in Rails, so the rewrite is gone.) The widest table has 36 columns, which needs Diesel's `64-column-tables` feature.
- **Mappings confirmed by tests:** Rails' microsecond `datetime(6)` text reads into `NaiveDateTime` (UTC); full 19-digit snowflakes round-trip as `i64`; Rails `INTEGER PRIMARY KEY`/foreign keys map to `i32`, which is fine for row ids. Decimals map to `f64`.
- **SQLite pragma order matters:** `busy_timeout` must be set *before* `journal_mode = WAL`, or connections the pool opens in parallel fail with "database is locked".
- **Toolchain:** `rust-version = "1.94"` is pinned in the workspace; `scheduled-thread-pool` (under r2d2) is held at 0.2.7 because 0.2.8 needs rustc 1.95 without declaring it.

**Runtime foundations (2026-11-30, pulled forward from Phase 4):** all three long-lived subsystems now run under the supervisor in one process: web, the job worker plus scheduler, and the Discord gateway. Each is wired end to end before any feature uses it.

- **`/ping`** is a smoke test through all of them: the gateway receives the interaction and replies over REST, then schedules `PingFollowup` 3 seconds out, which the worker runs to post a follow-up over REST.
- **Only recurring job:** `prune_finished_jobs` (hourly at :12, keeps 7 days). The Rails schedule moves over job by job.
- **Gateway optional:** without `DISCORD_BOT_TOKEN` it stays off and the rest runs. A fatal close (bad token, unapproved intents) stops the process.
- **Memory (release, gateway off):** 12.6 MB RSS idle, 12.7 MB after 500 page loads, up from 8.4 MB. The binary grew from 5 MB to 14 MB with twilight, rustls/ring, hyper and zstd. Gateway memory is unmeasured until a Rust test application exists (§12.5).
- **Tests:**
  - The queue, worker and scheduler run against a real migrated SQLite file: retries, timeouts, panics, crash recovery, drain-on-shutdown, unique keys, and two schedulers racing.
  - The REST paths (`/ping` reply, follow-up job) run against a fake Discord server through twilight's `proxy` setting.

### Phase 2 — Guild and Team Dashboard

- [ ] Implement guild models.
- [x] Resolve guild primary key mapping (PR #71).
- [ ] Implement team models.
- [ ] Implement guild and team repositories.
- [ ] Implement team category and type models.
- [ ] Implement dashboard query services.
- [ ] Implement guild and team page components.
- [ ] Reproduce representative Rails dashboard behaviour.
- [ ] Benchmark representative database-backed endpoints.

**Success condition:** Representative guild and team data can be displayed through the Rust application.

Development-only access may be used during this phase, but the application must not be publicly deployed without authentication and authorization.

### Phase 3 — Authentication and Authorization

- [ ] Implement Discord OAuth.
- [ ] Implement session storage.
- [ ] Implement login and logout.
- [ ] Implement authenticated user extraction.
- [ ] Implement guild authorization.
- [ ] Implement team officer authorization.
- [ ] Implement admin authorization.
- [ ] Implement CSRF protection.
- [ ] Implement cross-guild isolation tests.
- [ ] Establish public recruitment access policies.

**Success condition:** Authenticated users can access only the resources they are authorized to access.

### Phase 4 — Absence Tracking Proof of Concept

Absence tracking is the first complete architectural vertical slice.

- [ ] Implement absence models and repositories.
- [ ] Implement absence creation.
- [ ] Implement absence cancellation.
- [ ] Implement date parsing.
- [ ] Implement guild-local timezone handling.
- [x] Implement Discord gateway startup.
- [ ] Implement absence Discord commands.
- [ ] Implement absence dashboard views.
- [x] Evaluate persistent job execution.
- [ ] Implement delayed absence digests.
- [ ] Implement lead notifications.
- [ ] Implement restart recovery.
- [ ] Implement duplicate execution protection.
- [ ] Test the complete workflow.

**Success condition:** A user can report an absence through Discord, view it through the web application, and receive the appropriate scheduled notifications even after an application restart.

This phase is the primary architectural feasibility milestone.

### Phase 5 — Recruitment and Memberships

- [ ] Implement application questions and answers.
- [ ] Implement public recruitment pages.
- [ ] Implement Discord application interactions.
- [ ] Implement web application submission.
- [ ] Implement application acceptance and rejection.
- [ ] Implement application pause and resume.
- [ ] Implement application reminders and automatic rejection.
- [ ] Implement team memberships.
- [ ] Implement membership notes.
- [ ] Implement membership activation and archival.
- [ ] Implement Discord role synchronization.
- [ ] Implement team officer management.
- [ ] Implement team proposals.
- [ ] Implement roster publishing.

**Success condition:** Recruitment and membership workflows achieve behavioural parity with the Rails implementation.

### Phase 6 — External Integrations and Character Data

- [ ] Implement Battle.net OAuth account linking.
- [x] Implement Blizzard API clients. (Foundation: app-token client with profile and token lookups; more endpoints as features need them.)
- [ ] Implement character claiming and resolution.
- [ ] Implement character refresh workflows.
- [ ] Implement achievements.
- [ ] Implement professions and recipes.
- [ ] Implement PvP data.
- [ ] Implement Mythic+ data.
- [x] Implement Raider.IO clients.
- [x] Implement Warcraft Logs clients.
- [x] Implement WoWAudit clients.
- [ ] Implement role reward evaluation.
- [ ] Implement recurring synchronization jobs.
- [ ] Validate API rate limiting and retry behaviour.

**Success condition:** Character data and external integrations achieve functional parity without requiring additional infrastructure services.

### Phase 7 — Remaining Features and Operational Tooling

- [ ] Implement guild event management.
- [ ] Implement event reconciliation and cleanup.
- [ ] Implement remaining account settings.
- [ ] Implement remaining administrative functionality.
- [ ] Implement job monitoring.
- [ ] Implement required cache functionality.
- [ ] Implement required real-time frontend functionality.
- [ ] Evaluate React SSR.
- [ ] Complete feature parity audit.
- [ ] Complete security regression tests.

**Success condition:** All required production functionality has an equivalent Rust implementation.

### Phase 8 — Deployment and Benchmarking

- [ ] Create the Rust Dockerfile.
- [ ] Create the experimental Fly configuration.
- [ ] Deploy to a separate Fly application.
- [ ] Configure a separate persistent volume.
- [ ] Validate graceful shutdown.
- [ ] Validate subsystem failure handling.
- [ ] Validate database persistence.
- [ ] Validate job recovery.
- [ ] Measure idle memory.
- [ ] Measure representative active memory.
- [ ] Measure peak memory.
- [ ] Measure CPU utilization.
- [ ] Measure endpoint latency.
- [ ] Measure background job throughput.
- [ ] Evaluate 256 MiB machine configuration.
- [ ] Evaluate 128 MiB machine configuration if appropriate.
- [ ] Compare actual infrastructure costs.

**Success condition:** The Rust implementation demonstrates measurable resource improvements while maintaining acceptable functionality and performance.

### Phase 9 — Production Cutover

- [ ] Complete production readiness review.
- [ ] Identify pending Solid Queue jobs.
- [ ] Define job migration and reconciliation strategy.
- [ ] Establish database migration ownership.
- [ ] Create and verify a production backup.
- [ ] Test rollback procedures.
- [ ] Stop Rails background processing and Discord gateway.
- [ ] Transfer or prepare the production database.
- [ ] Start the Rust application.
- [ ] Validate authentication.
- [ ] Validate Discord connectivity.
- [ ] Validate pending and recurring jobs.
- [ ] Validate external integrations.
- [ ] Monitor memory and application errors.
- [ ] Retain Rails rollback capability until stability is established.

**Success condition:** The Rust application operates successfully in production without data loss or missing critical scheduled work.

### Phase 10 — Consolidation and Retrospective

- [ ] Remove obsolete Rails deployment configuration.
- [ ] Remove Rails application files when rollback is no longer required.
- [ ] Consolidate database migrations.
- [ ] Consolidate development tooling.
- [ ] Update repository documentation.
- [ ] Document architectural lessons.
- [ ] Identify reusable components.
- [ ] Evaluate whether the architecture should be applied to future projects.

**Success condition:** The repository contains a maintainable Rust application and documented findings applicable to future application development.

## 20. Performance Evaluation

### 20.1 Memory Targets

The current production machine is configured with 1,024 MiB of memory.

| Configuration | Allocated memory | Reduction |
|---|---:|---:|
| Existing Rails deployment | 1,024 MiB | Baseline |
| Initial Rust target | 256 MiB | 75% |
| Rust stretch target | 128 MiB | 87.5% |

These figures represent machine allocation targets, not measured application memory consumption.

Actual application memory must be measured before drawing conclusions.

### 20.2 Benchmark Stages

Memory consumption should be measured incrementally:

1. Existing Rails application.
2. Minimal Axum server.
3. Axum with Diesel and SQLite.
4. Representative application endpoints.
5. Inertia frontend serving.
6. Discord gateway.
7. Persistent background job system.
8. Combined application.
9. Combined application with representative workload.
10. Combined application with SSR, if introduced.

Incremental measurements should help identify which subsystems contribute most significantly to memory consumption.

### 20.3 Metrics

Record:

- Idle resident memory.
- Warm resident memory.
- Peak resident memory.
- Container or machine memory usage.
- CPU utilization.
- Startup duration.
- HTTP p50, p95, and p99 latency.
- Background job execution duration.
- Job throughput.
- SQLite contention and busy errors.
- External API request concurrency.
- Discord gateway cache consumption.
- Long-running memory growth.
- Monthly infrastructure cost.

### 20.4 Benchmark Methodology

Benchmarks should:

- Use release-mode Rust builds.
- Use comparable Rails production configurations.
- Use equivalent database contents.
- Use representative workloads.
- Include warm-up periods.
- Include recurring job execution.
- Include representative Discord activity.
- Account for filesystem cache and operating system memory.
- Distinguish process memory from total machine memory.
- Include sustained execution rather than only startup measurements.

Comparisons should avoid attributing unrelated frontend or workload differences to the programming language.

### 20.5 Success Criteria

The migration should be considered technically successful if it demonstrates:

- Required functional parity.
- Preservation of existing application data.
- Correct authentication and authorization.
- Persistent background job execution.
- Reliable Discord connectivity.
- Acceptable response latency.
- A substantial reduction in measured memory consumption.
- Successful operation on a 256 MiB machine, or a documented justification for a different allocation.
- No additional paid infrastructure services.
- Maintainable architectural conventions.
- Acceptable development complexity.

The 128 MiB configuration is a stretch goal rather than a production requirement.

## 21. Deployment Strategy

The Rust application should initially deploy independently of the Rails application.

Use:

```text
Dockerfile.rust
fly.rust.toml
```

The experimental Fly application must have its own application name, secrets, and persistent volume.

The production architecture should initially retain:

- A single Fly machine.
- One persistent SQLite volume.
- An always-on process.
- HTTP health checks.
- Automatic restart behaviour.

The machine must remain active because the Discord gateway and recurring background jobs require continuous execution.

A multi-stage Docker build should compile the Rust executable and frontend assets before copying the necessary runtime artifacts into a minimal production image.

The runtime image should not require the Rust compiler or Ruby runtime.

A JavaScript runtime should only be included if required for SSR or another demonstrated runtime requirement.

## 22. Rollback Strategy

The existing Rails application should remain deployable until the Rust implementation has demonstrated production stability.

Rollback must account for:

- Database schema compatibility.
- Changes made by the Rust application.
- Pending background jobs.
- Discord message and role side effects.
- Session incompatibility.
- External integration state.

Restoring an old database snapshot is not equivalent to a lossless rollback if users have created new data after cutover.

Before production migration, define whether rollback will use a backward-compatible database, a controlled reverse migration, or a maintenance window with explicitly accepted data-loss boundaries.

The Rails and Rust applications must not simultaneously process the same production jobs or Discord events.

## 23. Engineering Conventions

The following conventions should guide implementation:

- Prefer domain-oriented modules.
- Keep public module interfaces deliberate.
- Keep controllers and transport handlers thin.
- Make business workflows explicit.
- Use typed errors.
- Use database constraints to enforce persistent invariants.
- Prefer explicit transactions over implicit lifecycle callbacks.
- Avoid blocking asynchronous runtime threads.
- Bound background job and external request concurrency.
- Avoid unnecessary dependencies.
- Avoid premature generalization.
- Document architectural decisions when they materially affect future development.
- Preserve security and authorization guarantees even where availability requirements are modest.

New abstractions should emerge from concrete application requirements.

Where Rust provides a natural alternative to a Rails convention, prefer the Rust approach rather than reproducing Rails mechanically.

## 24. Reusable Architectural Findings

This project should produce more than a replacement Discord bot.

The following areas should be evaluated for reuse in future Rust web applications:

- Cargo workspace organization.
- Application composition and subsystem supervision.
- Axum router composition.
- Inertia integration.
- Typed frontend props.
- Authentication and session management.
- Authorization extractors.
- Diesel repository conventions.
- Transaction management.
- SQLite and PostgreSQL execution patterns.
- Persistent background jobs.
- External API client design.
- Structured error handling.
- Observability.
- Deployment tooling.

Reusable libraries or project templates should only be extracted after these patterns have been validated through actual application development.

CO Discord Bot should remain an application, not become a framework development project.

## 25. Open Technical Decisions

The following decisions remain subject to experimentation:

| Decision | Initial direction |
|---|---|
| Inertia adapter | **Decided:** hand-rolled for Inertia v3 (`crates/web/src/inertia.rs`); axum-inertia targets v2 |
| React SSR | Defer until baseline measurements exist |
| Persistent job framework | **Decided:** hand-rolled on Diesel (§14.1) |
| Job database placement | **Decided:** separate SQLite file (§9.6) |
| Session storage | SQLite-backed server-side sessions |
| Repository interfaces | Concrete repositories by default |
| External service interfaces | Core-defined traits where appropriate |
| TypeScript generation | Evaluate ts-rs and Specta |
| Cache implementation | Introduce only where required |
| Real-time transport | Select according to actual frontend requirements |
| Discord caching | No cache; GUILDS intent only until features need more (§12.1) |
| Database migration ownership | Rails until explicit cutover |
| Production memory allocation | Target 256 MiB; evaluate 128 MiB |
| Shared framework extraction | Defer until architectural patterns are validated |

These decisions should be resolved through implementation experience, correctness requirements, and measurement.

## 26. Final Evaluation

At the conclusion of the experiment, evaluate the Rust implementation against Rails across the following dimensions:

- Memory consumption.
- Infrastructure cost.
- CPU efficiency.
- Request latency.
- Startup time.
- Development productivity.
- Code maintainability.
- Compile-time guarantees.
- Testing ergonomics.
- Database ergonomics.
- Security implementation complexity.
- Dependency ecosystem maturity.
- Operational complexity.
- Suitability for larger applications.

The final outcome need not be a universal decision to replace Rails with Rust.

The objective is to establish an informed understanding of where Rust is advantageous, where Rails remains preferable, and which architectural patterns can be carried forward into future projects.
# GitLab Tokens Exporter Architecture

## Description

GitLab Tokens Exporter is a Prometheus exporter that reports the number of days remaining before GitLab tokens expire. It covers:

- project and group access tokens
- project and group deploy tokens
- project pipeline trigger tokens
- personal access tokens of project and group service accounts
- personal access tokens of users (administrator token required)

It only sends `GET` requests to GitLab.

## General Architecture

The application is a single Rust binary running on a single-threaded Tokio runtime (`current_thread`). It follows an actor model:

- a **state actor** owns the metrics and is the only task that reads or modifies them;
- a **timer actor** asks for a refresh at a fixed interval;
- an **Axum server** asks the state actor for the current state on each `/metrics` request;
- each refresh runs in a **collection task**, so the state actor keeps answering while GitLab is being scanned.

GitLab is therefore never queried during a scrape: `/metrics` returns the result of the last completed refresh.

## Sequence Diagram

```mermaid
sequenceDiagram
    participant Client as HTTP Client
    participant Server as Axum Server
    participant State as State Actor
    participant Timer as Timer Actor
    participant Collector as Collection Task
    participant GitLab as GitLab API

    Note over State, Timer: Startup: load CONFIG, state = Loading

    Timer->>State: Message::Update (first tick is immediate)
    State->>Collector: spawn get_gitlab_data()

    par Projects
        Collector->>GitLab: GET /projects
        Collector->>GitLab: GET /projects/:id/{access_tokens, deploy_tokens, triggers}
        Collector->>GitLab: GET /projects/:id/service_accounts
        Collector->>GitLab: GET /projects/:id/service_accounts/:user_id/personal_access_tokens
    and Groups
        Collector->>GitLab: GET /groups (and /groups/:id for parent paths)
        Collector->>GitLab: GET /groups/:id/{access_tokens, deploy_tokens}
        Collector->>GitLab: GET /groups/:id/service_accounts
        Collector->>GitLab: GET /groups/:id/service_accounts/:user_id/personal_access_tokens
    end

    opt SKIP_USERS_TOKENS is not "yes"
        Collector->>GitLab: GET /user
        opt current user is an administrator
            Collector->>GitLab: GET /users
            Collector->>GitLab: GET /personal_access_tokens
        end
        Collector->>Collector: drop tokens already found through a service account
    end

    Collector->>Collector: convert tokens to Prometheus text
    Collector->>State: Message::Set(Ok(metrics) or Err(message))
    State->>State: state = Loaded or Error

    Client->>Server: GET /metrics
    Server->>State: Message::Get
    State-->>Server: ActorState (through a oneshot channel)
    Server-->>Client: status code + body

    loop Every DATA_REFRESH_HOURS hours
        Timer->>State: Message::Update
        State->>Collector: spawn get_gitlab_data()
        Collector->>State: Message::Set(...)
    end
```

## Main Components

### 1. Main (`main.rs`)
- Initializes logging (`tracing`, filtered by `RUST_LOG`) and forces the configuration to load, so that an invalid configuration stops the program at startup
- Spawns the state and timer actors
- Serves HTTP on `0.0.0.0:3000`
- Exits with an error if an actor or the server stops, including after a `SIGTERM` (the server is shut down gracefully first)

### 2. Configuration (`config.rs`)
- Reads environment variables (and a `.env` file, whose values take precedence) into the global `CONFIG`
- Holds the shared GitLab `Connection` and the semaphore that limits concurrent requests
- The variables are documented in the [README](README.md#configuration)

### 3. State Actor (`state_actor.rs`)
- Processes three messages:
  - `Get`: sends back the current state
  - `Update`: spawns a collection task
  - `Set`: stores the result of a collection task
- Also contains the collection logic:
  - `get_tokens::<T>()`: all tokens of all projects or all groups
  - `get_users_tokens()`: users' personal access tokens
  - `get_gitlab_data()`: runs the above, deduplicates, and builds the response body

### 4. Timer Actor (`timer.rs`)
- Sends `Update` immediately, then every `DATA_REFRESH_HOURS` hours (1 to 24, default 6)

### 5. HTTP Server

| Route | State | Status | Body |
|---|---|---|---|
| `/` | any | `200` | `I'm Alive :D` |
| `/metrics` | `Loading` | `204` | empty |
| `/metrics` | `Loaded` | `200` | metrics |
| `/metrics` | `Error` | `500` | error message |

### 6. GitLab Modules (`gitlab/`)

| File | Content |
|---|---|
| `connection.rs` | HTTP client with retry middleware |
| `pagination.rs` | `get_paginated_items()`, which follows the `link` header |
| `root_resource.rs` | `GitlabRootResource` trait: collections that can be listed without a parent |
| `project.rs`, `group.rs` | Models, implement `GitlabRootResource` and `TokenSource` |
| `user.rs` | User model and current user lookup |
| `service_account.rs` | Service account model |
| `token.rs` | `Token`, `TokenOrigin`, the `TokenSource`, `SpecificToken` and `HasScopes` traits, date parsing |
| `token/access.rs` | Project and group access tokens, access levels |
| `token/deploy.rs` | Deploy tokens |
| `token/personal.rs` | Personal access tokens (users and service accounts) |
| `token/pipeline.rs` | Pipeline trigger tokens |

### 7. Prometheus Metrics (`prometheus_metrics.rs`)
- Converts a `Token` into a metric line (`TryFrom<&Token> for String`)
- Computes the number of days remaining, relative to the current UTC date
- Escapes label values

## Token Model

Deserialization and presentation are separated:

1. Each API response is decoded into a specific type (`AccessToken`, `DeployToken`, `PersonalAccessToken`, `PipelineTriggerToken`).
2. `SpecificToken::into_token()` pairs it with a `TokenOrigin` (`Project`, `Group`, `ProjectServiceAccount`, `GroupServiceAccount` or `User`), producing a `Token`.
3. The metrics module only deals with `Token`.

The `type` label is derived from the combination of both:

| Token kind | Origin | `type` label |
|---|---|---|
| Access | Project | `project_access` |
| Access | Group | `group_access` |
| Deploy | Project | `project_deploy` |
| Deploy | Group | `group_deploy` |
| Pipeline trigger | Project | `project_pipeline_trigger` |
| Personal access | Project service account | `project_service_account_personal_access` |
| Personal access | Group service account | `group_service_account_personal_access` |
| Personal access | User | `user_personal_access` |

Other combinations cannot be produced by the collection code, and `Token::type_()` treats them as unreachable.

`Project` and `Group` implement `TokenSource`, which provides the URLs and origins used by the generic `get_tokens::<T>()`. A new token kind or token source starts there.

## Data Collection

### Concurrency
- Projects and groups are collected concurrently. Users' tokens are collected afterwards.
- For each project or group, the token requests are spawned as separate tasks. Listing its service accounts (and computing a group's full path) is awaited inside the loop, so these steps are sequential across projects and across groups.
- `MAX_CONCURRENT_REQUESTS` (default 10) is a global semaphore shared by all tasks.

### Filtering
- `OWNED_ENTITIES_ONLY`: only lists projects and groups where the user is Owner
- Archived projects and groups are excluded
- `SKIP_NON_EXPIRING_TOKENS`: drops tokens without an expiration date
- `SKIP_USERS_TOKENS`: skips the users' tokens step
- `USERNAMES_FILTER`: restricts users' tokens to the listed usernames (service account tokens found through projects and groups are not affected)
- Users matching the project or group bot username pattern are ignored, as their tokens are access tokens

### Error Handling
- Transient failures (timeouts, connection errors, `408`, `429`, `5xx`) are retried with exponential backoff (`MAX_RETRIES`, `RETRY_BACKOFF_MS`).
- For access, deploy and trigger tokens and for service accounts, a `403` or `404` on the first page means the feature is unavailable for that project or group: a warning is logged and the result is empty.
- Any other error, including a response that cannot be decoded, fails the whole refresh. The state becomes `Error` and **replaces the previous metrics** until a later refresh succeeds.
- A non-administrator `GITLAB_TOKEN` is not an error: users' tokens are skipped with a warning.

### Caching
`group.rs` caches groups by id to build full paths without repeated requests. The cache lives as long as the process, so a renamed or moved parent group may keep its old path until restart.

## Application States

- `Loading`: initial state, until the first refresh completes. Later refreshes keep the previous state while they run.
- `Loaded(String)`: last refresh succeeded
- `Error(String)`: last refresh failed

## Metrics Format

Every token produces one sample of the `gitlab_token_days_remaining` gauge. The value is the number of days before expiration: negative if expired, `9999` if the token does not expire.

| Labels | Present on |
|---|---|
| `name`, `id`, `type` | all tokens (`name` is the description for trigger tokens) |
| `project`, `group`, `project_service_account`, `group_service_account` or `user` | all tokens, according to the origin |
| `project_name` or `group_name`, `service_account_username` | service account tokens |
| `web_url` | all tokens except users' |
| `active` | access and personal access tokens |
| `revoked`, `scopes` | all tokens except trigger tokens |
| `access_level` | access tokens |
| `expired` | deploy tokens |
| `username` | deploy and trigger tokens |
| `expires_at` | tokens with an expiration date |

Example:

```
gitlab_token_days_remaining{name="ci",id="1234",type="project_access",project="group/app",active="true",revoked="false",scopes="[read_api]",access_level="maintainer",web_url="https://gitlab.example.com/group/app",expires_at="2027-03-01"} 65
```

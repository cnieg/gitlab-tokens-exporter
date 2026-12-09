<p align="center">
  <img src="https://github.com/cnieg/gitlab-tokens-exporter/raw/main/logo.png" width="150" alt="logo">
</p>

# Gitlab tokens prometheus exporter

Exports the number of days before GitLab tokens expire as Prometheus metrics.

## Configuration

The following environment variables are **mandatory**:
```
GITLAB_HOSTNAME=<gitlab hostname>
GITLAB_TOKEN=<gitlab authentication token>
```

Optional environment variables **with** defaults values:
```
DATA_REFRESH_HOURS=6 (should be > 0 and <= 24 or else, it will be set to the default value: 6)
RUST_LOG=info (to configure the tracing crate)
MAX_CONCURRENT_REQUESTS=10
MAX_RETRIES=4 (number of times a transient gitlab API error is retried; 0 disables retrying)
RETRY_BACKOFF_MS=500 (base delay for the retry exponential backoff)
SKIP_USERS_TOKENS=no
SKIP_NON_EXPIRING_TOKENS=no
```

Optional environment variables **not** set by default:
```
ACCEPT_INVALID_CERTS=yes (DANGEROUS!!! disables HTTPS certificate validation when connecting to gitlab)
OWNED_ENTITIES_ONLY=yes (checks only owned projects and groups - useful for gitlab.com)
USERNAMES_FILTER=jenkins,renovate-bot (comma separated list of usernames)
```

## Getting Started

You can launch an instance using the following docker command :
```
docker run -it --rm -e "GITLAB_HOSTNAME=__hostname__" -e "GITLAB_TOKEN=__token__" cnieg/gitlab-tokens-exporter:latest
```

## Required permissions

The exporter only sends `GET` requests. Each token type comes from its own API endpoint, and each endpoint needs a different role on the project or group it is called for:

| `type` label | API endpoint | Minimum role |
|---|---|---|
| `project_access` | [`GET /projects/:id/access_tokens`](https://docs.gitlab.com/api/project_access_tokens/#list-all-project-access-tokens) | Maintainer |
| `group_access` | [`GET /groups/:id/access_tokens`](https://docs.gitlab.com/api/group_access_tokens/#list-all-group-access-tokens) | Owner |
| `project_deploy` | [`GET /projects/:id/deploy_tokens`](https://docs.gitlab.com/api/deploy_tokens/#list-project-deploy-tokens) | Maintainer |
| `group_deploy` | [`GET /groups/:id/deploy_tokens`](https://docs.gitlab.com/api/deploy_tokens/#list-group-deploy-tokens) | Maintainer |
| `project_pipeline_trigger` | [`GET /projects/:id/triggers`](https://docs.gitlab.com/api/pipeline_triggers/#list-project-trigger-tokens) | Maintainer (1) |
| `project_service_account_personal_access` | [`GET /projects/:id/service_accounts`](https://docs.gitlab.com/api/service_accounts/#list-all-project-service-accounts), then [`GET /projects/:id/service_accounts/:user_id/personal_access_tokens`](https://docs.gitlab.com/api/service_accounts/#list-all-personal-access-tokens-for-a-project-service-account) | Maintainer (2) |
| `group_service_account_personal_access` | [`GET /groups/:id/service_accounts`](https://docs.gitlab.com/api/service_accounts/#list-all-group-service-accounts), then [`GET /groups/:id/service_accounts/:user_id/personal_access_tokens`](https://docs.gitlab.com/api/service_accounts/#list-all-personal-access-tokens-for-a-group-service-account) | Owner (2) |
| `user_personal_access` | [`GET /users`](https://docs.gitlab.com/api/users/#list-all-users) and [`GET /personal_access_tokens`](https://docs.gitlab.com/api/personal_access_tokens/#list-all-personal-access-tokens) | Administrator (3) |

To find the projects and groups, the exporter also calls `GET /user`, `GET /projects`, `GET /groups` and `GET /groups/:id`.

1. GitLab returns `403` on this endpoint to everyone, Owners and administrators included, when CI/CD or the repository is disabled in the project, or when the project or one of its parent groups is scheduled for deletion.
2. Group, subgroup and project service accounts are available on every tier since GitLab 18.11. On GitLab Self-Managed and GitLab Dedicated, a group Owner who is not an administrator must also be [allowed to create service accounts](https://docs.gitlab.com/administration/settings/account_and_limit_settings/#allow-top-level-group-owners-to-create-service-accounts) (see the [prerequisites](https://docs.gitlab.com/api/service_accounts/#group-service-accounts)).
3. Nobody is an administrator on GitLab.com.

None of the endpoints above depends on the tier (Free, Premium or Ultimate).

### Which token to use

- **GitLab.com**: a token of a top-level group Owner, with `OWNED_ENTITIES_ONLY=yes` (without it, `GET /projects` returns every public project on GitLab.com) and `SKIP_USERS_TOKENS=yes`. The personal access tokens of human users are not exported.
- **GitLab Self-Managed and GitLab Dedicated**: an administrator token gets every token type, including the users' personal access tokens. A token of a user who is not an administrator needs `OWNED_ENTITIES_ONLY=yes`, as on GitLab.com.

With `OWNED_ENTITIES_ONLY=yes`, only the projects and groups where the token's user has the Owner role are scanned.

### Token scopes

- Legacy scopes: `read_api` is enough. Keep in mind that, combined with the Owner role, `read_api` also gives read access to the CI/CD variable values and to the repositories.
- [Fine-grained personal access token](https://docs.gitlab.com/auth/tokens/fine_grained_access_tokens/) (GitLab 19.2 and later): it can be limited to what the exporter reads. Grant these [permissions](https://docs.gitlab.com/auth/tokens/fine_grained_access_tokens_rest/):
  - all memberships: `read_group`, `read_project`, `read_resource_access_token`, `read_deploy_token`, `read_trigger`, `read_service_account`, `read_service_account_personal_access_token`
  - user: `read_group`, `read_project`, `read_user`

  This set was tested on GitLab.com with a group Owner, not with an administrator for the users tokens. Fine-grained tokens are exported with `scopes="[granular]"`.

A step-by-step example, with a dedicated group service account and a fine-grained token, is in [this comment](https://github.com/cnieg/gitlab-tokens-exporter/issues/253#issuecomment-6862792173).

## Known limitations

When launching the exporter, it will first get infos on **all** the gitlab tokens (unless `OWNED_ENTITIES_ONLY` is set to `yes`), so it can take some time depending on the number of projects/groups/users to scan.<br />

The exporter returns `204 No Content` until the first scan is done.

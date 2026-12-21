# Operation and recovery

Run as a dedicated unprivileged user with a persistent writable directory and restrictive permissions. Use umask 077. Run one instance per file. Start the native binary under a process supervisor, restart on failure and capture stderr. Schema creation happens on startup. Unknown schema versions fail closed. Stop the process before switching binaries or restoring data.

Setting | Default | Meaning
---|---|---
DB_PATH | hotbrown.sqlite | SQLite path relative to process directory
LAB_ADDR | 127.0.0.1:8787 | one HTTP listener. Non-loopback binds omit private routes
PUBLIC_ONLY | 0 | set 1 to omit the private router even on loopback
LAB_HOSTS | 127.0.0.1,localhost | comma-separated accepted operator hostnames, no ports
LAB_NAME | Hot Brown | header
LAB_DEPARTMENT | Department of Applied Bean Thermodynamics | institution
LAB_TAGLINE | Coffee go brrr. | header copy
ROASTER | ROEST sample roaster | default for new roasts and current equipment shown in the public archive
FONT_DIR | fonts | directory with regular.woff2 and italic.woff2
PUBLIC_FONTS | 1 | allow the two supplied webfonts in public pages and static builds. Keep files outside version control.

Configure process environment and restart. Set the server timezone to the operator's timezone for default dates and resting days. Review dates manually on UTC containers.

See docs/roasts.md for optional ROEST_ARCHIVE, ROEST_MACHINE, ROEST_TOKEN_FILE, ROEST_MAX_PAGES and ARCHIVE_URL settings. Mount archives and token files read-only and readable by the container service user.

## Hosting hotbrown.coffee

Open /journal/ to browse. Log in at /login to manage the same journal. Never proxy the local combined service. For remote personal access use an SSH tunnel. For hotbrown.coffee deploy the static output below or run a separate public-only instance with PUBLIC_ONLY=1 and no import credentials. Verify /journal/edit and /journal/edit/export.json return 404 before proxying that instance. Example for a public-only host

    hotbrown.coffee {
        reverse_proxy 127.0.0.1:8787
    }

Only released snapshots appear on the public routes. Keep proxy caching off to reflect withdrawals promptly.

## Container

    docker build -t hotbrown:0.2.0 .
    docker run -d --name hotbrown --restart unless-stopped -p 127.0.0.1:8787:8787 -v hotbrown-data:/data hotbrown:0.2.0
    docker logs hotbrown
    curl -f http://127.0.0.1:8787/

The container serves only public pages. Mount a populated data volume and licensed fonts as required. Stop and remove the container with docker stop hotbrown then docker rm hotbrown. Keep the volume.

## Backup and rollback

Create a unique protected backup in a trusted directory. Adjust the path for DB_PATH.

    umask 077
    backup="journal-$(date +%Y%m%d-%H%M%S).sqlite"
    sqlite3 hotbrown.sqlite ".backup '$backup'"
    sqlite3 "$backup" 'PRAGMA integrity_check; PRAGMA user_version; SELECT count(*) FROM journal;'

Expect ok and version 2. Also verify SELECT count(*) FROM captures and SELECT count(*) FROM releases against the expected import and publication counts. Store an encrypted off-host copy before upgrades. To restore, stop the service and preserve the current database and any sidecars. Copy the backup into a fresh directory owned by the service account. Point DB_PATH there and start with the listener bound to loopback away from the public proxy. Verify counts, balances, last experiment and publication state before restoring proxy access. For rollback pair the previous binary with its pre-upgrade backup. Inspect missing intervening entries separately.

If startup fails check directory permissions, free ports and database version. For a 403 use an allowed host and same-origin navigation. For empty telemetry check the recorded temperature column. The journal loads into memory for each request. Use this build for modest single-roaster workloads.

## Optional static deployment

Run make static from the project directory against an existing journal. The command opens DB_PATH read-only and writes one consistent snapshot under target/site. Serve just that directory at the web root with directory index support. No Rust server or database is needed on the host. Include the WOFF2 files only where permitted. PUBLIC_FONTS=0 omits them.

The export includes public pages, released reports, interactive individual charts and downloads. Multi-record comparisons, import and editing require the app. Replace the entire deployed directory after publication or withdrawal and purge old cached files. An old deployment continues to serve its old snapshot until replaced. Never upload the project directory.

## Owner account

The local app creates DB_PATH.setup-code beside the journal database on first startup. With the default settings, read it locally using cat hotbrown.sqlite.setup-code. Use it at /login to choose one username and a password of 15 characters or more. The app removes the setup code after enrollment. There is no registration or default password.

DB_PATH.auth.sqlite contains the owner password hash (Argon2id) and session digests. Local browser sessions last up to 30 days and survive server restarts. Log out to revoke the current browser session. Keep your OS account, database and backups private. The CLI and direct filesystem access do not use HTTP authentication. Cookies are scoped to the host, so use only trusted services on the same host. Access the HTTP operator service via loopback or an SSH tunnel only.

To reset a forgotten password, stop the local service, move the .auth.sqlite file and any sidecars to protected storage, and restart to generate a fresh setup code. This invalidates all existing sessions. Leave the roast database intact. A restored roast backup without the auth file requires first-time setup. Public-only servers and static builds omit authentication and all owner tools.

## GitHub Pages

The application and its public snapshot share https://github.com/ducks/hotbrown.coffee. Edit the Rust application and static templates at the repository root. The public/ directory contains generated files only. GitHub Pages serves that directory at https://hotbrown.coffee/. The SQLite journal stays on the local machine.

- To preview, run make static and serve target/site locally.
- To include layout or content changes in a branch, run make snapshot against the authoritative journal, review git diff and git status, then commit public/ with the source changes. Merge into main with git merge --no-ff and push.
- To publish journal changes directly from a clean main checkout, run make deploy. This refreshes public/, commits changed output and pushes main. It requires Git, rsync and GitHub authentication. Use the original database or set DB_PATH to a restored copy. An empty journal would replace the published archive with an empty one.

The Pages workflow runs on changes to public/ or the workflow on main and can be dispatched manually. It adds fonts/regular.woff2 and fonts/italic.woff2 to the deployment artifact from the base64-encoded DIALOGUE_REGULAR and DIALOGUE_ITALIC Actions secrets. No database, application server or ROEST credentials are needed on GitHub.

Withdrawals remove files from the next hosted version. Previously published content remains in Git history. Review new releases before pushing.

## Recovered notebook pages

Follow docs/roasts.md for the v1 transport. Before importing, back up the database as above. Rehearse with DB_PATH pointing to a second copy of the backup. Check status counts, repeat the import and confirm zero new entries. Compare the pre-existing captures, releases and journal rows against the backup. Keep raw files, database copies and preview logs outside public/. Run make check, then make snapshot against the intended journal. Inspect new reports and downloads for source references, notes and unresolved measurements. Publish the reviewed files through the main branch workflow.

## Public analytics

The shared theme script loads GoatCounter only on https://hotbrown.coffee.
Page views use the pathname without query strings or fragments. HTMX swaps
and theme changes do not trigger new views. Local previews require no analytics
service. The dashboard at https://stats.hotbrown.coffee runs separately on
Pond. See pond-nix for provisioning and recovery.

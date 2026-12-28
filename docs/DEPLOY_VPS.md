# TIMuRu on a VPS: server setup and first install

The runbook for putting one shop's TIMuRu on a 1 GB VPS (decision D1: a VPS, printers polling over CloudPRNT). **Status: documentation only. The VPS is not provisioned yet.** Every app step below was rehearsed on 2026-12-26 from the staging copy (section 9). The server steps (sections 1–3) follow the procedure already used for the owner's other Sakura VPS; they have not been run for TIMuRu.

What goes where:

| Concern | Source of truth |
|---|---|
| Server: panel, packet filter, SSH, firewall, swap | This file, sections 1–3 |
| PostgreSQL on the host, 1 GB tuning | This file, section 4 |
| The app: bundle, layout, config, provision, systemd, backups, restore | `docs/OPERATIONS.md` (the steps are not repeated here; section 5 lists only what to know on a VPS) |
| Reverse proxy or tunnel and the staff allowlist | This file, section 6, and `docs/HARDWARE.md` "Reverse proxy and tunnel" |

The stack is **a release bundle run by systemd, with PostgreSQL on the host**. There is no Docker and no container web server: TLS comes from a Cloudflare tunnel (section 6).

## 0. Target and decisions

| Item | Value |
|---|---|
| Plan | Sakura VPS 1G (1 GB RAM, 2 vCPU class) |
| OS | Debian 12 amd64 (administrator user `debian`) |
| Database | PostgreSQL **16** from the PostgreSQL project's apt repository. Debian 12's own package is 15, and OPERATIONS needs 16 or newer. The rehearsal ran on 16.16 |
| App | `timuru-<sha>.tar.gz` from `scripts/build_release.sh`, under `/opt/timuru`, unit `timuru.service` |
| Public URL | `https://<shop domain>` through a **Cloudflare named tunnel**. Ports 80 and 443 stay closed |
| Printers | Star mC-Print over CloudPRNT, polling `https://<shop domain>/cloudprnt` |
| Square | Deferred (release audit §10): no `SQUARE_*` variables at all |
| Takeout | Off on branch 1 (release audit §10). Clear REL-16 and REL-17 before anyone turns it on |

## 1. Sakura panel

1. **Order** the VPS 1G with OS **Debian 12 amd64**. You set the initial administrator password during the order. Sakura does not keep it and cannot reissue it, so store it in a password manager.
2. **Panel:** sign in at the Sakura VPS control panel (member ID, member password, SMS one-time code). Start the server once (サーバー操作 → 起動) until it shows 稼動中.
3. **Administrator user:** on Debian it is `debian`. `root` cannot log in with a password.
4. **Account SSH keys** (SSHキー管理) apply only when the OS is installed. A key registered later does not give access to a running server; put it into `authorized_keys` by hand (section 2).
5. **Packet filter** (パケットフィルター設定): after install the only entry is `SSH / TCP 22 / すべて許可`. **With the Cloudflare tunnel, add nothing**, not even the Web preset. The tunnel connects outwards, so 80 and 443 can stay closed. (Only if you choose nginx with Let's Encrypt instead, add the **Web** preset for 80 and 443.) SSH itself is narrowed on the server (section 2.3).
6. **Recovery:** the panel's **VNCコンソール** ignores the packet filter and nftables, and still accepts the `debian` password. Use it if SSH ever locks you out.

## 2. First login and SSH hardening

### 2.1 Keys

From the build machine: `ssh debian@<server IP>` with the order-time password. Append each operator's **public** key (`ssh-keygen -t ed25519`; the private key never leaves its machine) to `/home/debian/.ssh/authorized_keys` and `/root/.ssh/authorized_keys` (mode 700 for the directory, 600 for the file). Test `ssh debian@<ip> whoami` and `ssh root@<ip> whoami` without a password **before** the next step.

### 2.2 Key-only SSH

As root:
```sh
cat > /etc/ssh/sshd_config.d/99-key-only.conf <<'EOF'
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin prohibit-password
PubkeyAuthentication yes
EOF
sshd -t && systemctl restart ssh
```
Check that `ssh -o PreferredAuthentications=password -o PubkeyAuthentication=no debian@<ip>` ends in `Permission denied (publickey)`.

### 2.3 SSH only from the operator's address (nftables)

Bots start guessing SSH passwords within minutes of a server going live, and the packet filter allows SSH from everywhere, so narrow it on the server. Find the operator's public address in the server's own journal (`journalctl -u ssh --since today | grep Accepted`), then as root:
```sh
cat > /etc/sshguard.nft <<'EOF'
table inet sshguard {
    chain input {
        type filter hook input priority -10; policy accept;
        iif "lo" accept
        ip saddr <operator IP> tcp dport 22 accept
        tcp dport 22 drop
    }
}
EOF
printf '#!/bin/sh\nnft delete table inet sshguard 2>/dev/null || true\nnft -f /etc/sshguard.nft\n' > /usr/local/sbin/sshguard.sh
chmod +x /usr/local/sbin/sshguard.sh
cat > /etc/systemd/system/sshguard.service <<'EOF'
[Unit]
Description=Restrict SSH to the operator's address
Wants=network-pre.target
Before=network-pre.target ssh.service
[Service]
Type=oneshot
ExecStart=/usr/local/sbin/sshguard.sh
RemainAfterExit=yes
[Install]
WantedBy=multi-user.target
EOF
systemctl daemon-reload && systemctl enable --now sshguard.service && nft list table inet sshguard
```
If the operator's address changes, SSH locks out. Recover through the VNC console: edit `/etc/sshguard.nft`, then `systemctl restart sshguard`.

## 3. Base setup

As root:
```sh
apt-get update && apt-get -y upgrade
apt-get install -y ca-certificates curl gnupg rsync unattended-upgrades
timedatectl set-timezone Asia/Tokyo
dpkg-reconfigure -plow unattended-upgrades       # security updates on
# 2 GB swap: required on the 1 GB plan (cushion for PostgreSQL and photo resizing)
fallocate -l 2G /swapfile && chmod 600 /swapfile && mkswap /swapfile && swapon /swapfile
echo '/swapfile none swap sw 0 0' >> /etc/fstab
echo 'vm.swappiness=10' > /etc/sysctl.d/90-swap.conf && sysctl --system
free -h                                          # Swap: 2.0Gi
```
The timezone matters for people reading the logs and timers. The app itself computes business dates in Asia/Tokyo whatever the host's zone is.

## 4. PostgreSQL 16 on the host

```sh
install -d /usr/share/postgresql-common/pgdg
curl -fsSL -o /usr/share/postgresql-common/pgdg/apt.postgresql.org.asc https://www.postgresql.org/media/keys/ACCC4CF8.asc
echo "deb [signed-by=/usr/share/postgresql-common/pgdg/apt.postgresql.org.asc] https://apt.postgresql.org/pub/repos/apt bookworm-pgdg main" > /etc/apt/sources.list.d/pgdg.list
apt-get update && apt-get install -y postgresql-16 postgresql-client-16
```
It listens on localhost only by default. Keep it that way: the app, the backups and `--provision` all connect to `localhost:5432`. `pg_hba.conf` already requires a password (scram) for local TCP connections.

**1 GB profile** (`/etc/postgresql/16/main/conf.d/timuru.conf`, then `systemctl restart postgresql`):
```ini
max_connections = 40            # app pool + backup proof + psql, with headroom
shared_buffers = 128MB
effective_cache_size = 384MB
work_mem = 4MB
maintenance_work_mem = 64MB
wal_buffers = 4MB
max_wal_size = 512MB
```
Create the roles and the database exactly as OPERATIONS §2 step 3 says (owner role with `CREATEDB CREATEROLE`; let `--provision` create the runtime role).

## 5. The app (follow OPERATIONS.md §2)

Do OPERATIONS §2 steps 2–9 in order. On a VPS, note:

- **Build on the build machine, never on the server**, from a committed tree: `scripts/build_release.sh` must print a name without `-dirty`. Copy the `.tar.gz` with `scp` and check its `sha256sum` on both ends.
- **Settings** (`/etc/timuru/config.toml`, from the bundle's `config/config.production.toml.example`). Change every `EDIT` line:
  - `public_base_url = "https://<shop domain>"` (the QR codes encode it, so set it before printing table cards);
  - `staff_allowed_ips` = the shop's own public address(es) (section 6);
  - `trusted_proxy_ips = ["127.0.0.1/32"]` (cloudflared on the same host);
  - printer channels `cloudprnt` with each station's MAC from its self-test slip;
  - the `[database]` names and roles.
  - Keep `port = 3200`, `bind_host = "127.0.0.1"` and `cookie_secure = true`.
- **Secrets** (`/etc/timuru/timuru.env`, root:timuru 0640): generate every password **on the server** (`openssl rand -base64 33`) and never copy them anywhere else. Add `TRUST_CF_CONNECTING_IP=1` for the tunnel. Set `CLOUDPRNT_USERNAME`/`CLOUDPRNT_PASSWORD`. For backups set `BACKUP_PSQL_MODE=local` (PostgreSQL is on the host) and `PGPASSWORD` (the owner role's password). Remove `STAFF_EMAIL`/`STAFF_PASSWORD` after the first `--provision`.
- **Sizing for 1 GB:** `db_max_connections = 10` and `worker_stack_mib = 8`. The bundle used about 28 MB of resident memory in the rehearsal, so PostgreSQL is the main consumer.
- **Backups off the machine:** set `BACKUP_COPY_TO` to a host the `timuru` user reaches with a key. A backup kept only on the VPS does not survive losing the VPS.
- **Every later release** goes through `scripts/deploy.sh` (OPERATIONS §3). Rehearse it with `DEPLOY_DRY_RUN=1` first.

## 6. Public URL: Cloudflare named tunnel

The rehearsal ran through a Cloudflare tunnel (a temporary quick tunnel). Production uses a **named** tunnel on the shop's domain, which needs a Cloudflare account with the domain's DNS on Cloudflare.

```sh
# Cloudflare's apt repository (see Cloudflare's cloudflared install page), then:
apt-get install -y cloudflared
cloudflared tunnel login                         # authorise the shop's zone
cloudflared tunnel create timuru
cloudflared tunnel route dns timuru <shop domain>
cat > /etc/cloudflared/config.yml <<'EOF'
tunnel: timuru
credentials-file: /root/.cloudflared/<tunnel id>.json
ingress:
  - hostname: <shop domain>
    service: http://127.0.0.1:3200
  - service: http_status:404
EOF
cloudflared service install && systemctl enable --now cloudflared
```

**Staff allowlist through the tunnel** (rehearsed):
- the app trusts `CF-Connecting-IP` only from loopback, with `TRUST_CF_CONNECTING_IP=1` and `trusted_proxy_ips = ["127.0.0.1/32"]`;
- Cloudflare's edge refuses a visitor-sent `CF-Connecting-IP` with error 1000, so a visitor cannot spoof the allowlist;
- a visitor-sent `X-Forwarded-For` is ignored;
- `/admin` from any address outside the list answers 404.

One consequence to remember: any process **on the VPS itself** can send the header to `127.0.0.1:3200`. Keep the host single-purpose.

**Choosing `staff_allowed_ips`:** it must be the shop's fixed public address (/32, or a narrow range). **A shop line with a changing address will lock staff out of `/admin`.** Confirm the line has a fixed address before go-live. Staff on mobile data cannot reach `/admin`; that is by design.

If the shop line also has IPv6, list its IPv6 range (usually a /56 or /64) next to the IPv4 address: the two families never match each other, and a phone that connects over IPv6 would get a 404. To open `/admin` to every address on purpose, list both wildcards, `["0.0.0.0/0", "::/0"]`; with only one of them the log warns at startup.

## 7. Printers over CloudPRNT

On each printer's web setup:
- CloudPRNT on;
- server URL `https://<shop domain>/cloudprnt`;
- user name and password = `CLOUDPRNT_USERNAME`/`CLOUDPRNT_PASSWORD`, or the values typed in Admin → Printers;
- polling time **2 s on the counter** printer (the receipt and drawer kick wait for the next poll) and the 5 s default on the kitchen printer (`docs/CLOUDPRNT.md`, shop setup values).

Read the MAC from the printer's self-test slip into `kitchen_printer_mac`/`counter_printer_mac`, or into Admin → Printers. Cloudflare's certificate is publicly trusted, so the printer needs no extra certificate.

## 8. Day-one checks (after section 5 step 9)

Run these once, in a browser, through `https://<shop domain>`. All of them passed in the rehearsal:

1. Owner sign-in at `/admin`; the `staff_session` cookie is `Secure; HttpOnly`.
2. Settings → Shop: name, address, phone, **issuer name and registration number** (T + 13 digits; any other shape shows a warning). Takeout stays **off**.
3. Categories: create the first one (either "Add a category" or "New Category"). Items: create one and upload a photo; the photo is served from `uploads_dir`.
4. Tables: create a table, then open its QR on a phone. Order from the menu: cart → review → order.
5. The kitchen ticket prints over CloudPRNT. Billing: start the bill (the bill slip prints), take cash (the receipt prints), then issue a formal receipt (it prints the issuer details).
6. No Square text on any page; `/takeout` shows "not available".
7. Register: opening float, then Day closing → count → **Close the day (Z)**. The difference should be ¥0.
8. `systemctl start timuru-backup`, then `journalctl -u timuru-backup -n 5` ends with **PROVEN**.

## 9. Rehearsal record (2026-12-26, staging copy, local only)

**Release copy:** `~/projects/restaurant-order-staging`, cloned at `spec-alignment-phase-2` `86bbb6b`. **Bundle:** `dist/timuru-86bbb6b.tar.gz` (12 MB, sha256 `dfab97b4…6b071807`, built clean, rustc 1.99.1). Runtime layout under `.staging/` (excluded from git): `opt/` (bundle, `current` symlink), `etc/` (config, env, secrets; mode 0600), `var/lib/timuru/uploads`, `var/log/timuru`, `var/backups/timuru`.

**Results** (owner account, branch 1, no menu at the start; browser checks run in Chromium through the public tunnel URL):

| Step | Result |
|---|---|
| `provision.sh` on a clean database `restaurant_order_staging` with the bundle binary | ✅ 71 migrations. 1 owner, 1 branch, 1 shop profile, 1 printer row, no menu, tables or orders. Takeout off, invoice fields empty, runtime role without privileges. A second run applied 0 |
| Production gate | ✅ Booted with `environment = "production"`. A loopback `public_base_url` was refused at boot, with the reason named |
| Tunnel, cookies, allowlist | ✅ `staff_session` is `Secure; HttpOnly; SameSite=Lax; Path=/admin`. `/admin` from loopback without the header answers 404. A visitor-sent `CF-Connecting-IP` was refused by Cloudflare (error 1000). `X-Forwarded-For` was ignored |
| Shop profile with issuer name and registration number | ✅ Saved, no warning. Takeout stayed off |
| Category, item, photo upload | ✅ The photo and its sizes were written to `uploads_dir` and served through the tunnel; the bundle's `assets/` was untouched. Finding F-1 (below) |
| Table, QR order on a phone, cash payment | ✅ The QR opened the menu; the order went through cart → review → order; cash ¥3,000 for ¥2,400 showed change ¥600 |
| Printing: two simulated Star printers polling **the public URL** over CloudPRNT | ✅ Unauthenticated poll → 401. Kitchen ticket, bill slip, receipt and formal receipt all printed and settled as `printed`. A confirmation with an unreadable status left the job pending and re-offered it, after which it printed and settled. The receipt, bill slip and formal receipt carry `登録番号 T…`, and the formal receipt also carries the issuer name |
| Square, takeout | ✅ No Square text on the bill, billing, dashboard, register, closing, reports, shop, printers, setup or home pages. Counter entry has no Takeout button. `/takeout` shows the not-available page |
| Z-close | ✅ Float ¥20,000, cash sales ¥2,400, expected ¥22,400, counted ¥22,400, difference ¥0, tax row 10% ¥2,400 / ¥218 |
| Backup and deploy dry run with the bundle's scripts | ✅ `backup_db.sh` PROVEN (44 tables, plus the photo archive). `DEPLOY_DRY_RUN=1 deploy.sh` took a PROVEN backup and printed the switch, restart and health steps. Restarted with nothing pending, healthz 200 |
| Errors in the app logs during the rehearsal | 0 |

**Where staging differed from production, and why:**

| Setting | Staging | Production | Why |
|---|---|---|---|
| `port` | 3201 | 3200 | The development app holds 3200 on the build machine |
| `public_base_url` | a temporary `*.trycloudflare.com` quick tunnel | the shop's domain on a named tunnel | No domain or Cloudflare account for the shop yet. The quick tunnel's name changes on every start, so the config was written after the tunnel came up |
| `staff_allowed_ips` | the build machine's address as Cloudflare's edge reported it | the shop's fixed address | Only the rehearsal machine had to reach `/admin` |
| `log_dir`, `uploads_dir`, `ASSETS_DIR`, `CONFIG_PATH` | under `~/projects/restaurant-order-staging/.staging/` | `/var/log/timuru`, `/var/lib/timuru/uploads`, `/opt/timuru/current/assets`, `/etc/timuru` | No root on the build machine. Same layout, different prefix |
| Database | the shared development PostgreSQL 16 container, its own database and its own roles (`timuru_staging_owner`, `timuru_staging_app`) | PostgreSQL 16 on the host | Its own roles so that `--provision` never touches the development roles' passwords |
| Backups | `BACKUP_PSQL_MODE=docker` | `local` | PostgreSQL runs in a container on the build machine |
| Service | a port-scoped start/stop script with the same env file, working directory and binary | `timuru.service` under systemd | No systemd service on the build machine. The unit's hardening (`ProtectSystem`, `ReadWritePaths`) is therefore **not yet exercised**, so check it on the VPS |
| Printers | two simulated CloudPRNT printers with made-up MACs | real mC-Print printers | The real-printer proof waits for the owner |
| Owner account | a staging-only address and a generated password | the owner's own | Fresh staging-only secrets |

**Findings and fixes** (the fixes are in the development tree, awaiting the owner's approval):

- **F-1** On a new install, the category sheet's "Add a category" did nothing: it cloned the last editable row, and the only row is the read-only system category. "New Category" worked. Rows added from the sheet also started hidden. *Fix:* the sheet builds new rows from a blank row template, which starts visible. Proven in a browser on a fresh branch at 390/768/1440 in EN and JA, and by reskin check RS-13b.
- **F-2** `scripts/provision.sh` read the owner role with a pattern that kept a trailing `# comment`, so it failed on the production template (`user = "…"   # EDIT …`). *Fix:* the comment is stripped. Also, `PROVISION_CONFIG` and `PROVISION_ENV_FILE` let it provision another installation's settings. `provision.sh --proof` passes.
- **F-3** `scripts/deploy.sh` given `/opt/timuru/current` (the live symlink) as the bundle would have pointed `current` at itself. *Fix:* the bundle path is resolved to its real directory. Proven by a dry run.

## 10. Open before the real deploy

1. **Rebuild the bundle after the F-1..F-3 commit.** The rehearsed bundle `timuru-86bbb6b` does not contain the fixes.
2. **Domain and Cloudflare account** for the named tunnel; the public URL is fixed before table QR cards are printed.
3. **The shop's fixed public address** for `staff_allowed_ips` (section 6).
4. **The real-printer proof** (MACs, CloudPRNT through the domain): waiting for the owner.
5. **Legal items:** REL-16 and REL-17 are parked while takeout is off. The wording on receipts is a professional's check (release audit §10).
6. **An off-machine backup target** for `BACKUP_COPY_TO`.
7. On the VPS, confirm the systemd hardening of `timuru.service` and `timuru-backup.service` with a real start, a backup and a photo upload, since none of these ran under systemd in the rehearsal.

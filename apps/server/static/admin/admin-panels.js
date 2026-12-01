"use strict";

const invitationStates = {
  pending: ["Pending", "accent"],
  used: ["Redeemed", "ok"],
  expired: ["Expired", "warn"],
  revoked: ["Revoked", "danger"],
};

async function loadInvitations() {
  const { invitations } = await api("GET", "/admin/invitations");
  const body = $("#invitations-body");
  body.replaceChildren();
  $("#invitations-empty").hidden = invitations.length > 0;
  for (const invitation of invitations) {
    const [label, tone] = invitationStates[invitation.state] || [invitation.state, ""];
    body.append(el("tr", {},
      el("td", {}, el("code", { text: `····-····-${invitation.hint}` })),
      el("td", { text: invitation.note || "—" }),
      el("td", {}, el("span", { class: `pill ${tone}`, text: label })),
      el("td", { text: when(invitation.expires_at) }),
      el("td", { text: invitation.used_by || "—" }),
      el("td", { class: "row-actions" }, invitation.state === "pending"
        ? el("button", {
          type: "button", class: "small danger", text: "Revoke",
          "aria-label": `Revoke the invitation ${invitation.hint}`,
          onclick: () => revoke(invitation),
        })
        : null)));
  }
}

async function revoke(invitation) {
  try {
    await api("DELETE", `/admin/invitations/${invitation.id}`);
    notify("Invitation revoked.");
    await loadInvitations();
  } catch (err) {
    notify(err.message, true);
  }
}

$("#invitation-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const form = event.currentTarget;
  const data = Object.fromEntries(new FormData(form));
  formError(form, "");
  busy(form, true);
  try {
    const created = await api("POST", "/admin/invitations", { note: data.note || "", hours: Number(data.hours) });
    $("#created-value").textContent = created.code;
    $("#created-code").hidden = false;
    $("#copy-code").focus();
    form.reset();
    await loadInvitations();
  } catch (err) {
    formError(form, err.message);
  } finally {
    busy(form, false);
  }
});

$("#copy-code").addEventListener("click", async () => {
  const code = $("#created-value").textContent;
  try {
    await navigator.clipboard.writeText(code);
    notify("Code copied.");
  } catch {
    const range = document.createRange();
    range.selectNodeContents($("#created-value"));
    getSelection().removeAllRanges();
    getSelection().addRange(range);
    notify("Select the code and copy it with Ctrl+C.");
  }
});

const monthFormat = new Intl.DateTimeFormat("en", { month: "long", year: "numeric", timeZone: "UTC" });

function fillMonths(select) {
  const now = new Date();
  for (let back = 0; back < 12; back += 1) {
    const date = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - back, 1));
    const value = `${date.getUTCFullYear()}-${String(date.getUTCMonth() + 1).padStart(2, "0")}`;
    const label = monthFormat.format(date);
    select.append(el("option", { value, text: label.charAt(0).toUpperCase() + label.slice(1) }));
  }
}

async function loadUsage() {
  const input = $("#usage-month");
  if (!input.options.length) fillMonths(input);
  const usage = await api("GET", `/admin/usage?month=${encodeURIComponent(input.value)}`);
  $("#usage-total").textContent = bytes(usage.total);
  $("#usage-quota").textContent = usage.quota_bytes ? bytes(usage.quota_bytes) : "No limit";
  const body = $("#usage-body");
  body.replaceChildren();
  $("#usage-empty").hidden = usage.users.length > 0;
  const scale = usage.quota_bytes || Math.max(1, ...usage.users.map((user) => user.bytes));
  for (const user of usage.users) {
    const ratio = Math.min(1, user.bytes / scale);
    const over = usage.quota_bytes && user.bytes >= usage.quota_bytes;
    const fill = el("span");
    fill.style.width = `${(ratio * 100).toFixed(1)}%`;
    body.append(el("tr", {},
      el("td", { text: user.username }),
      el("td", {}, el("div", {
        class: `bar${over ? " over" : ""}`, role: "img",
        "aria-label": usage.quota_bytes ? `${Math.round(ratio * 100)}% of the quota` : bytes(user.bytes),
      }, fill)),
      el("td", { class: "num", text: bytes(user.bytes) })));
  }
}

$("#usage-month").addEventListener("change", () => loadUsage().catch((err) => notify(err.message, true)));

async function loadRooms() {
  const { rooms } = await api("GET", "/admin/rooms");
  $("#rooms-count").textContent = rooms.length;
  $("#rooms-relayed").textContent = rooms.filter((room) => room.relayed).length;
  $("#rooms-guests").textContent = rooms.reduce((sum, room) => sum + room.guests, 0);
  const body = $("#rooms-body");
  body.replaceChildren();
  $("#rooms-empty").hidden = rooms.length > 0;
  rooms.forEach((room, index) => {
    body.append(el("tr", {},
      el("td", { text: `Room ${index + 1}` }),
      el("td", { class: "num", text: room.guests }),
      el("td", {}, el("span", { class: `pill ${room.relayed ? "accent" : ""}`, text: room.relayed ? "Yes" : "Direct only" })),
      el("td", { class: "num", text: bytes(room.relay_bytes) }),
      el("td", { class: "num", text: room.relay_dropped })));
  });
}

async function loadSettings() {
  const s = await api("GET", "/admin/settings");
  const tls = { "self-signed": "Self-signed (development only)", files: "Operator certificate" }[s.tls_mode] || s.tls_mode;
  const rows = [
    ["Server", `${s.public_host} (UDP ${s.public_udp_port}, TCP ${s.public_tcp_port})`],
    ["Version", `coroom-server ${s.version} · protocol ${s.protocol}`],
    ["Certificate", tls],
    ["Certificate fingerprint", s.certificate_fingerprint],
    ["Expires", s.certificate_not_after ? dateFormat.format(new Date(s.certificate_not_after)) : null],
    ["User sign-up", s.registration === "invite" ? "The administrator or with an invitation code" : "The administrator only"],
    ["Relay", s.relay_enabled ? "Enabled" : "Disabled"],
    ["Monthly relay quota", s.relay_quota_gb_per_month > 0 ? `${s.relay_quota_gb_per_month} GB per host` : "No limit"],
    ["Limit per room", s.relay_max_kbps > 0 ? `${(s.relay_max_kbps / 1000).toLocaleString("en")} Mbit/s` : "No limit"],
    ["Guests per room", s.max_guests_per_room],
    ["UDP reachable", s.udp_reachable === null ? "Not checked yet" : (s.udp_reachable ? "Yes" : "No (check the UDP port; a NAT without hairpinning also gives “no”)")],
    ["Last check", s.udp_checked_at ? dateFormat.format(new Date(s.udp_checked_at)) : null],
    ["Development mode", s.dev_mode ? "Yes: COROOM_DEV_TOKEN is set" : "No"],
  ];
  const list = $("#settings-list");
  list.replaceChildren();
  for (const [name, value] of rows) {
    if (value === null || value === undefined) continue;
    list.append(el("dt", { text: name }), el("dd", { text: value }));
  }
  const source = el("a", { href: s.source_url, text: s.source_url });
  source.rel = "noopener";
  list.append(el("dt", { text: "Source code" }), el("dd", {}, source));
}

const loaders = { users: loadUsers, invitations: loadInvitations, usage: loadUsage, rooms: loadRooms, settings: loadSettings };

function select(section) {
  if (!loaders[section]) section = "users";
  for (const button of $$(".sidebar button")) {
    if (button.dataset.section === section) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
  for (const node of $$(".content > section")) node.hidden = node.id !== `section-${section}`;
  history.replaceState(null, "", `#${section}`);
  if (roomsTimer) { clearInterval(roomsTimer); roomsTimer = null; }
  if (section === "rooms") roomsTimer = setInterval(() => loadRooms().catch(() => {}), 5000);
  loaders[section]().catch((err) => notify(err.message, true));
}

for (const button of $$(".sidebar button")) {
  button.addEventListener("click", () => {
    select(button.dataset.section);
    $("#principal").focus();
  });
}

$(".sidebar").addEventListener("keydown", (event) => {
  const buttons = $$(".sidebar button");
  const index = buttons.indexOf(document.activeElement);
  if (index < 0) return;
  const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
  if (!step) return;
  event.preventDefault();
  buttons[(index + step + buttons.length) % buttons.length].focus();
});

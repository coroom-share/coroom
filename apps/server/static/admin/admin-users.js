"use strict";

async function loadUsers() {
  const { users } = await api("GET", "/admin/users");
  const body = $("#users-body");
  body.replaceChildren();
  $("#users-empty").hidden = users.length > 0;
  for (const user of users) {
    const self = me && me.user.id === user.id;
    const state = user.disabled
      ? el("span", { class: "pill danger", text: "Disabled" })
      : el("span", { class: "pill ok" }, el("span", { class: `dot${user.online ? " on" : ""}`, "aria-hidden": "true" }), user.online ? "Online" : "Active");
    const actions = el("td", { class: "row-actions" },
      el("button", {
        type: "button", class: "small", text: user.is_admin ? "Remove admin" : "Make admin",
        "aria-label": `${user.is_admin ? "Remove administrator from" : "Make administrator"} ${user.username}`,
        onclick: () => patchUser(user, { is_admin: !user.is_admin }),
      }),
      el("button", {
        type: "button", class: "small", text: "Password",
        "aria-label": `Reset the password of ${user.username}`,
        onclick: () => openPassword(user),
      }),
      user.avatar == null ? null : el("button", {
        type: "button", class: "small danger", text: "Remove avatar",
        "aria-label": `Remove the avatar of ${user.username}`,
        onclick: () => removeAvatar(user),
      }),
      self ? null : el("button", {
        type: "button", class: `small${user.disabled ? "" : " danger"}`, text: user.disabled ? "Enable" : "Disable",
        "aria-label": `${user.disabled ? "Enable" : "Disable"} ${user.username}`,
        onclick: () => {
          if (!user.disabled && !confirm(`Disable ${user.username}? Their sessions will be closed.`)) return;
          patchUser(user, { disabled: !user.disabled });
        },
      }),
      self ? null : el("button", {
        type: "button", class: "small danger", text: "Delete",
        "aria-label": `Delete the account of ${user.username}`,
        onclick: () => deleteUser(user),
      }));
    const picture = user.avatar == null ? null : el("img", { class: "avatar", alt: "", width: 32, height: 32 });
    if (picture) loadAvatar(picture, user);
    body.append(el("tr", {},
      el("td", { class: "who" }, el("div", { class: "who-row" }, picture, el("div", {}, el("strong", { text: user.display_name }), el("span", { text: `@${user.username}${self ? " · you" : ""}` })))),
      el("td", {}, user.is_admin ? el("span", { class: "pill accent", text: "Administrator" }) : "User"),
      el("td", {}, state),
      el("td", { class: "num", text: user.devices }),
      el("td", { text: when(user.last_seen_at) }),
      actions));
  }
}

async function loadAvatar(img, user) {
  try {
    const response = await fetch(`${API}/users/${user.id}/avatar`, {
      headers: { Authorization: `Bearer ${token}` },
      cache: "no-store",
    });
    if (!response.ok) return;
    const url = URL.createObjectURL(await response.blob());
    img.addEventListener("load", () => URL.revokeObjectURL(url), { once: true });
    img.src = url;
  } catch {}
}

async function removeAvatar(user) {
  if (!confirm(`Remove the avatar of ${user.username}? It stops showing right away; they can upload another one.`)) return;
  try {
    await api("DELETE", `/admin/users/${user.id}/avatar`);
    notify(`${user.username}: avatar removed.`);
    await loadUsers();
  } catch (err) {
    notify(err.message, true);
  }
}

async function deleteUser(user) {
  if (!confirm(`Delete the account of ${user.username}? Their sessions are closed and their devices, friendships, avatar and relay usage are erased. This cannot be undone.`)) return;
  try {
    await api("DELETE", `/admin/users/${user.id}`);
    notify(`${user.username}: account deleted.`);
    await loadUsers();
  } catch (err) {
    notify(err.message, true);
  }
}

async function patchUser(user, change) {
  try {
    await api("PATCH", `/admin/users/${user.id}`, change);
    notify(`${user.username}: changes saved.`);
    await loadUsers();
  } catch (err) {
    notify(err.message, true);
  }
}

$("#user-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const form = event.currentTarget;
  const data = Object.fromEntries(new FormData(form));
  if (!form.checkValidity()) return formError(form, "The username must have 3 to 32 characters (letters, digits, “.”, “-”, “_”) and the password at least 12.");
  formError(form, "");
  busy(form, true);
  try {
    const user = await api("POST", "/admin/users", {
      username: data.username,
      password: data.password,
      display_name: data.display_name || undefined,
      is_admin: data.is_admin === "on",
    });
    form.reset();
    notify(`User ${user.username} created. They can log in with “coroom login”.`);
    await loadUsers();
  } catch (err) {
    formError(form, err.message);
  } finally {
    busy(form, false);
  }
});

let passwordUser = null;
function openPassword(user) {
  passwordUser = user;
  const dialog = $("#password-dialog");
  $("#password-user").textContent = user.username;
  formError($("#password-form"), "");
  $("#password-form").reset();
  $("#password-form [name=username]").value = user.username;
  dialog.showModal();
}

$("#password-cancel").addEventListener("click", () => $("#password-dialog").close());
$("#password-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const form = event.currentTarget;
  const password = new FormData(form).get("password");
  if (!form.checkValidity()) return formError(form, "The password must have at least 12 characters.");
  busy(form, true);
  try {
    await api("POST", `/admin/users/${passwordUser.id}/password`, { password });
    $("#password-dialog").close();
    notify(`Password of ${passwordUser.username} changed; their sessions have been closed.`);
  } catch (err) {
    formError(form, err.message);
  } finally {
    busy(form, false);
  }
});

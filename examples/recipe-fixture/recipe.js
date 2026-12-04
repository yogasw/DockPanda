const conversations = [
  { id: "dm-ana", title: "Ana Rivera", kind: "Direct message", unread: true, muted: false },
  { id: "dm-lee", title: "Lee Chen", kind: "Direct message", unread: true, muted: false },
  { id: "group-design", title: "Design team", kind: "Group conversation", unread: true, muted: false },
  { id: "dm-muted", title: "Muted thread", kind: "Direct message", unread: true, muted: true },
];
const conversationRoot = document.querySelector("#conversations");
const noticeRoot = document.querySelector("#notifications");

function badgeCount() {
  return conversations.filter((item) => item.kind === "Direct message" && !item.muted && item.unread).length;
}

function render() {
  const count = badgeCount();
  document.querySelector("#badge-count").textContent = String(count);
  const badge = document.querySelector("#badge");
  badge.textContent = String(count);
  badge.hidden = count === 0;
  conversationRoot.replaceChildren(...conversations.map((item) => {
    const row = document.createElement("li");
    const input = document.createElement("input");
    input.type = "checkbox";
    input.checked = item.unread;
    input.setAttribute("aria-label", `Unread ${item.title}`);
    input.addEventListener("change", () => { item.unread = input.checked; render(); });
    const details = document.createElement("span");
    details.className = "meta";
    const title = document.createElement("span");
    title.textContent = item.title;
    title.className = item.unread ? "unread" : "";
    const kind = document.createElement("span");
    kind.textContent = `${item.kind}${item.muted ? " · muted" : ""}`;
    kind.className = item.muted ? "muted" : "kind";
    details.append(title, kind);
    row.append(input, details);
    return row;
  }));
}

function publishFixtureNotification(conversation) {
  document.querySelector("#status").textContent = `Fixture event: ${conversation.title}`;
  document.querySelector("#notifications .empty")?.remove();
  const card = document.createElement("article");
  card.className = "notice";
  const text = document.createElement("span");
  text.textContent = `New message in ${conversation.title}`;
  const open = document.createElement("button");
  open.type = "button";
  open.textContent = "Open conversation";
  open.addEventListener("click", () => {
    conversation.unread = false;
    render();
    document.querySelector("#status").textContent = `Opened fixture conversation: ${conversation.title}`;
  });
  card.append(text, open);
  noticeRoot.prepend(card);
}

document.querySelector("#send-message").addEventListener("click", () => {
  const target = conversations.find((item) => item.id === "dm-ana");
  target.unread = true;
  render();
  publishFixtureNotification(target);
});

render();

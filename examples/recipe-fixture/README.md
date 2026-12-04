# Offline badge and notification fixture

Serve this directory as static files and open its `index.html` in DockPanda. It uses four local conversation records and makes no service requests or account connections. The expected badge starts at **2**: unread direct messages count, while group and muted conversations do not. Mark one direct message read to check that the badge falls to 1.

Use **Simulate a new DM** to create a deterministic in-page notification preview. Its **Open conversation** action marks the selected item read. This fixture tests the recipe's filtering and click behavior; it does not claim OS notifications, audio delivery, a live Slack/WhatsApp adapter, or DockPanda badge events are implemented.

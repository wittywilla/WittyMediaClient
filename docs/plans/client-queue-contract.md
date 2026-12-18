> The play queue's contract with the server and the next steps for it, copied from the session notes on 2026-12-18.

# Play queue (agreed 2026-12-18 with rust-library + web; contract commit to come)
Ownership: per sign-in session; new session starts with a copy of the profile's latest queue; GET /queues -> [{sessionId, deviceName, current?: {title, subtitle?, picture?}, changedAt}]; PUT /queue {from: sessionId} copies.
GET /queue -> {version, items:[{entryId,itemId,title,subtitle?,picture?,kind,hasVideo,runtimeMs,played}], current?, shuffle, repeat: off|one|all}; empty = items [].
Writes need If-Match: <version>; stale 412 {queue}; missing 428. Max 1000 entries (413 queue_full); played capped 100.
PUT /queue {items:[itemId], start?, shuffle?} | {from}; POST /queue/items {items, at: next|end}; DELETE /queue/items/{entryId}; PUT /queue/items/{entryId}/position {index}; PUT /queue/current {entryId}; PATCH /queue {shuffle?, repeat?}.
POST /queue/advance {direction: next|previous, from: entryId, device, maxBitrateKbps} (same device/bitrate as startPlayback) -> current != from: {queue} unchanged; else {queue, playback} or 204 at end.
startPlayback answer: kind, hasVideo, next?: {entryId?, itemId, title, subtitle?, picture?, kind, reason: episode|album|collection|queue, autoplay, countdownSec}.
Live event {type:"queue", version}: fetch when newer (idle cost low).
Shared behaviour: Previous in first 3 s goes back an entry, else restarts; player chosen by hasVideo (full player vs music bar); next-up counts down countdownSec when autoplay.
Client to build: queue screen, Play next / Add to queue actions, music bar, next-up countdown, previous rule, hand-over ("continue from <device>"), journeys incl. two-players-at-end.

## AS BUILT (rust-library, contract ee8bbe19b, impl f1fe15696 on WittyMediaServer branch lib/collections; not on rust-server-0.10 base until library PRs merge — pin witty-client-api to the lib/collections rev meanwhile, move to base when merged)
- Writes take ?version=<n> (not If-Match): missing 428 version_needed; stale 412 stale_queue, Problem.current: Queue.
- advanceQueue always 200 QueueAdvance {queue, playback?, ended?}; end + repeat off -> ended:true.
- listQueues -> {queues:[QueueSummary{sessionId, deviceName, current?, changedAt}]}.
- QueueEntry.picture = picture id for getPicture.
- Live event {kind:"queue", id:"<version>"}.
- Ops: getQueue, startQueue, changeQueue, listQueues, addToQueue, removeFromQueue, moveInQueue, setQueueCurrent, advanceQueue {direction, from, device, maxBitrateKbps?}.
- Next-up order: queue > collection > next episode > next track. countdownSec 8 (0 for songs). Playback.next being wired into startPlayback.
STATUS: start when a subagent slot frees (4 running).

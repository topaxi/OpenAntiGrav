# oag-thread

A closure on another thread on every target: `std::thread` natively, a Web
Worker on the module's shared memory in the browser, where the page's thread must
never block. `par_map` runs a few independent items at once (one after another in
the browser). `prepared::Prepared` is the shape for work started ahead of the
screen that shows it: poll, bounded wait, take or fall back. Natively, `poller`
asks a number once a period off the frame loop. `worker::background` is the one
thread a race starts with, for the jobs that come in the middle of it (a song's
free, the next song's fetch), so that none starts a thread there;
`threads_started` counts what this crate has started. `load_program_ahead` has that
worker bring the program itself into memory, one call on every platform
([program pages](../../docs/architecture/program-pages.md)).

No workspace dependency; the race load, the music fetch and the audio render loop
sit above it. See [web](../../docs/tools/web.md).

# spygirl

![A picture of me running spygirl on VSCode, targetting ripgrep.](./media/spygirl.png)

> A tool to **track process creation**, and **automatically suspend new processes** (based on a text match).

## What can it do?
```text
> .\target\debug\spygirl.exe --help

Watch for new processes and suspend them

Usage: spygirl.exe [OPTIONS] <CHILD>

Arguments:
  <CHILD>
          Child process name(s) to watch for (case-insensitive, supports * wildcard). Multiple patterns can be separated by `;` (e.g. "python.exe;ruby.exe;node*")

Options:
      --parent <PARENT>
          Parent process filter: a PID number or a process name (supports * wildcard)

      --clean
          Suppress debug output of processes being spawned by targets

      --interval <INTERVAL>
          Polling interval in milliseconds

          [default: 50]

      --filter <FILTER>
          Exclude filter for debug output. Processes matching these patterns are hidden from debug lines.

          Semicolon-delimited patterns (e.g. "conhost*;csrss*") or a path to a newline-delimited file of patterns.

  -h, --help
          Print help (see a summary with '-h')
```

## License
[The Unlicense](./LICENSE)
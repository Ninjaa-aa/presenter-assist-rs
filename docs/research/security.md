# Security

Checked 15 December 2026.

- **API keys:** read from the environment (`ANTHROPIC_API_KEY`,
  `GEMINI_API_KEY`) or the config file. The config folder is mode 700 and
  the file mode 600, written atomically (`crates/pa-store`). Keys are kept
  in a type whose debug output is redacted, so they don't reach logs.
- **What leaves the machine:** only when asked (a shortcut or button), a
  JPEG of the screen and the typed question go to the configured provider.
  Ask without the screen sends only the text. Nothing is sent on a timer.
- **Logging:** errors go to standard error; screenshots and answers aren't
  written to disk. The saved screen choice is a portal token, not an image.
- **Local commands:** the command socket is in a mode-700 folder; it takes
  only known command names.
- **The private prompt** in gnome-hide-from-capture answers only processes
  that own a hidden window, one prompt at a time, and never while the
  screen is locked.
- **Abuse:** a hidden overlay could be misused to cheat in interviews or
  exams. The project is scoped to presentations and work walkthroughs, says
  so in the README, and adds nothing aimed at assessment or proctoring
  software.

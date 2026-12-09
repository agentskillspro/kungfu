# Record the TUI with VHS (https://github.com/charmbracelet/vhs):
#   scripts/screenshots/record-tui.sh
Output tui.gif
Set Shell "bash"
Set FontSize 16
Set Width 1200
Set Height 720
Set Theme "Catppuccin Mocha"
Set Padding 20
Hide
Type "export PATH=/vhs:$PATH OPENAI_API_KEY= && clear" Enter
Show
Type "kungfu tui --mock --skills-dir /vhs/skills" Enter
Sleep 2s
Type "i"
Type "Echo hello from the sandbox"
Enter
Sleep 3s
Screenshot tui.png
Sleep 500ms

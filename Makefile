PREFIX ?= $(HOME)/.local
BINDIR  = $(PREFIX)/bin
APPDIR  = $(PREFIX)/share/applications
ICONDIR = $(PREFIX)/share/icons/hicolor/256x256/apps

install: target/release/ahoiprank
	install -Dm755 target/release/ahoiprank $(DESTDIR)$(BINDIR)/ahoiprank
	install -Dm644 assets/ahoiprank.desktop $(DESTDIR)$(APPDIR)/ahoiprank.desktop
	install -Dm644 assets/ahoiprank.png $(DESTDIR)$(ICONDIR)/ahoiprank.png
	-update-desktop-database $(DESTDIR)$(APPDIR) 2>/dev/null
	-gtk-update-icon-cache -qtf $(DESTDIR)$(PREFIX)/share/icons/hicolor 2>/dev/null

uninstall:
	rm -f $(DESTDIR)$(BINDIR)/ahoiprank
	rm -f $(DESTDIR)$(APPDIR)/ahoiprank.desktop
	rm -f $(DESTDIR)$(ICONDIR)/ahoiprank.png

.PHONY: install uninstall

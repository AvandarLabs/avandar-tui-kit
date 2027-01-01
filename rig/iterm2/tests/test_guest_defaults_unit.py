"""Guest iTerm2 defaults backup and restore, run against local stand-in tools."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from driver.cli_args import DriverRuntimeError


class GuestDefaultsRestoreTests(unittest.TestCase):
    def test_restore_replaces_preference_daemon_cache_before_it_can_flush_test_values(self):
        import os
        import plistlib
        import shlex
        import subprocess
        from driver.iterm_window.guest_defaults import GuestDefaultsBackup, restore_guest_defaults
        from driver.guest_scripts import ACTIVATE_SETTINGS_BINARY
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            preferences=root/'restored preferences.plist'
            cached=root/'cached preferences.plist'
            backup_file=root/'original backup.plist'
            original=plistlib.dumps({'NoSyncLaunchExperienceControllerRunCount':7,'NoSyncSuppressedAlertsCatalog':[]})
            modified=plistlib.dumps({'NoSyncLaunchExperienceControllerRunCount':99,'NoSyncSuppressedAlertsCatalog':['test']})
            backup_file.write_bytes(original)
            preferences.write_bytes(modified);cached.write_bytes(modified)
            killall=root/'killall'
            killall.write_text('#!/bin/sh\nfor argument in "$@"; do\n if [ "$argument" = cfprefsd ]; then cp "$ITERM_TEST_CACHE" "$ITERM_TEST_PREFS"; fi\ndone\n')
            defaults=root/'defaults'
            defaults.write_text('#!/bin/sh\nif [ "$1" = import ]; then\n cp "$3" "$ITERM_TEST_PREFS"\n cp "$3" "$ITERM_TEST_CACHE"\nfi\n')
            activate=root/'activate';activate.write_text('#!/bin/sh\nexit 0\n')
            for executable in [killall,defaults,activate]: executable.chmod(0o755)
            environment={**os.environ,'ITERM_TEST_CACHE':str(cached),'ITERM_TEST_PREFS':str(preferences)}
            def execute_guest(command,**unused):
                translated=command.replace('~/Library/Preferences/com.googlecode.iterm2.plist',shlex.quote(str(preferences)))
                translated=translated.replace('killall ',shlex.quote(str(killall))+' ').replace('defaults ',shlex.quote(str(defaults))+' ')
                translated=translated.replace(ACTIVATE_SETTINGS_BINARY,shlex.quote(str(activate)))
                self.assertNotIn('~/Library/',translated)
                return subprocess.run(['/bin/bash','-c',translated],env=environment,check=True,capture_output=True,text=True)
            vm=mock.Mock();vm.exec_guest.side_effect=execute_guest
            restore_guest_defaults(vm,GuestDefaultsBackup(str(backup_file),True,True,True,False))
            self.assertEqual(plistlib.loads(preferences.read_bytes()),plistlib.loads(original))
            self.assertFalse(backup_file.exists())

    def test_failed_import_keeps_backup_attempts_globals_and_propagates_failure(self):
        import os
        import shlex
        import subprocess
        from driver.iterm_window.guest_defaults import GuestDefaultsBackup, restore_guest_defaults
        from driver.guest_scripts import ACTIVATE_SETTINGS_BINARY
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory); backup=root/'original backup.plist';events=root/'cleanup.log'
            backup.write_bytes(b'original preferences')
            defaults=root/'defaults'
            defaults.write_text('#!/bin/sh\nif [ "$1" = import ]; then exit 73; fi\nprintf "%s\\n" "$*" >> "$ITERM_TEST_EVENTS"\n')
            killall=root/'killall';killall.write_text('#!/bin/sh\nprintf "killall %s\\n" "$*" >> "$ITERM_TEST_EVENTS"\n')
            activate=root/'activate';activate.write_text('#!/bin/sh\nprintf "activate\\n" >> "$ITERM_TEST_EVENTS"\n')
            for executable in [defaults,killall,activate]: executable.chmod(0o755)
            def execute_guest(command,**kwargs):
                translated=command.replace('killall ',shlex.quote(str(killall))+' ').replace('defaults ',shlex.quote(str(defaults))+' ')
                translated=translated.replace(ACTIVATE_SETTINGS_BINARY,shlex.quote(str(activate)))
                self.assertNotIn('~/Library/',translated)
                result=subprocess.run(['/bin/bash','-c',translated],env={**os.environ,'ITERM_TEST_EVENTS':str(events)},capture_output=True,text=True,check=False)
                if result.returncode and kwargs.get('should_check',True):
                    raise DriverRuntimeError(f'Guest restoration failed with code {result.returncode}.','test')
                return result
            vm=mock.Mock();vm.exec_guest.side_effect=execute_guest
            with self.assertRaises(DriverRuntimeError) as error:
                restore_guest_defaults(vm,GuestDefaultsBackup(str(backup),True,True,True,False))
            self.assertIn('73',str(error.exception))
            self.assertEqual(backup.read_bytes(),b'original preferences')
            cleanup=events.read_text()
            self.assertIn('write -g com.apple.swipescrolldirection -bool true',cleanup)
            self.assertIn('write com.apple.WindowManager EnableStandardClickToShowDesktop -bool false',cleanup)
            self.assertIn('killall cfprefsd',cleanup)
            self.assertIn('activate',cleanup)

    def test_new_run_refuses_to_overwrite_retained_recovery_backup(self):
        import shlex
        import subprocess
        from driver.iterm_window.guest_defaults import backup_guest_defaults
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);backup=root/'retained.plist';current=root/'current.plist'
            backup.write_bytes(b'original recovery settings');current.write_bytes(b'modified test settings')
            def execute_guest(command,**kwargs):
                if 'cp ' not in command: raise DriverRuntimeError('Backup setup unexpectedly continued.','test')
                translated=command.replace('~/Library/Preferences/com.googlecode.iterm2.plist',shlex.quote(str(current)))
                translated=translated.replace('/tmp/tuikit_iterm2_plist_backup.plist',shlex.quote(str(backup)))
                result=subprocess.run(['/bin/bash','-c',translated],capture_output=True,text=True,check=False)
                if result.returncode and kwargs.get('should_check',True): raise DriverRuntimeError('Guest command failed.','test')
                return result
            vm=mock.Mock();vm.exec_guest.side_effect=execute_guest
            with self.assertRaises(DriverRuntimeError) as error: backup_guest_defaults(vm)
            self.assertEqual(backup.read_bytes(),b'original recovery settings')
            self.assertIn('/tmp/tuikit_iterm2_plist_backup.plist',error.exception.message)
            self.assertIn('defaults import com.googlecode.iterm2',error.exception.recovery_hint)

    def test_each_launch_keeps_its_own_preferences(self):
        import os
        import plistlib
        import shlex
        import subprocess
        from driver.iterm_window import SessionLaunchSpec, configure_iterm_preferences
        from driver.tart_vm import GUEST_SHARED_ROOT

        with tempfile.TemporaryDirectory() as directory:
            home = Path(directory)
            preferences = home / "Library/Preferences/com.googlecode.iterm2.plist"
            preferences.parent.mkdir(parents=True)
            preferences.write_bytes(plistlib.dumps({"New Bookmarks": [{}]}))
            vm = mock.Mock(shared_dir=home)
            commands = []
            for identifier, allowed in [("first", False), ("second", True)]:
                spec = SessionLaunchSpec(identifier, "/bin/true", [], should_allow_clipboard_access=allowed)
                configure_iterm_preferences(vm, spec)
                lines = vm.exec_guest.call_args.args[0].splitlines()
                invocation = next(line for line in lines if "_iterm_prefs_updater.py" in line)
                commands.append([arg.replace(GUEST_SHARED_ROOT, directory) for arg in shlex.split(invocation)[1:]])
            self.assertNotEqual(commands[0], commands[1])
            for command, allowed in zip(commands, [False, True], strict=True):
                subprocess.run([sys.executable, "-B", *command], check=True, env={**os.environ, "HOME": directory})
                self.assertIs(plistlib.loads(preferences.read_bytes())["AllowClipboardAccess"], allowed)


if __name__ == '__main__':
    unittest.main()

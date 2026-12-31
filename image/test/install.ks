# Answers for image/install-test.sh. "All disks" is on purpose: the installer itself must
# keep the disk with Windows out.
%include /usr/share/anaconda/interactive-defaults.ks
lang en_US.UTF-8
keyboard us
timezone Etc/UTC --utc
zerombr
clearpart --all --initlabel
autopart --type=plain --encrypted --passphrase=veyl-disk
poweroff

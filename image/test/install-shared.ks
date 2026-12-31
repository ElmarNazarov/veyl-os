# Answers for "image/install-test.sh <variant> shared": Veyl goes into the free space of the
# disk that has Windows, and no partition may be deleted.
%include /usr/share/anaconda/interactive-defaults.ks
lang en_US.UTF-8
keyboard us
timezone Etc/UTC --utc
ignoredisk --only-use=nvme0n1
clearpart --none
autopart --type=plain --encrypted --passphrase=veyl-disk
poweroff

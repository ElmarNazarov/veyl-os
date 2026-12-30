# Runs after the image is on the disk.

# Accept only signed updates. "bootc install" has this option, but Anaconda does not use it.
%post --log=/var/log/veyl-install.log
set -eu
bootc switch --mutate-in-place --enforce-container-sigpolicy --transport registry @TARGET@
%end

# Secure Boot: ask the firmware helper to add the key that signs the NVIDIA modules.
# Nothing is trusted yet: at the next start the user confirms it on the blue screen.
%post --nochroot --log=/mnt/sysroot/var/log/veyl-install-secure-boot.log
/usr/libexec/veyl/request-key /mnt/sysroot
%end

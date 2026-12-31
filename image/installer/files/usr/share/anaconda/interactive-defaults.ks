# Anaconda asks for everything that is not here. image/build.sh puts the system on the ISO
# next to the installer, as compressed layers.
bootc --source-imgref oci:/run/initramfs/live/veyl-image:veyl --target-imgref @TARGET@

%post --nochroot --erroronfail --log=/mnt/sysroot/var/log/veyl-install.log
/usr/libexec/veyl/finish-install /mnt/sysimage /mnt/sysroot
%end

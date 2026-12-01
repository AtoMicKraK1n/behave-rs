target: /usr/bin/tar

## create_archive
filesystem: /etc/group, /etc/nsswitch.conf, /etc/passwd, /lib64/libacl.so.1, /lib64/libc.so.6, /lib64/libgcc_s.so.1, /lib64/libm.so.6, /lib64/libnss_systemd.so.2, /lib64/libpcre2-8.so.0, /lib64/libselinux.so.1, /lib64/libtinfo.so.6, /proc/sys/kernel/random/boot_id, data/config.txt, data/notes.txt
network: unix:/run/systemd/userdb/io.systemd.DropIn, unix:/run/systemd/userdb/io.systemd.DynamicUser, unix:/run/systemd/userdb/io.systemd.Home, unix:/run/systemd/userdb/io.systemd.Machine, unix:/run/systemd/userdb/org.gnome.DisplayManager
process: /bin/sh, /usr/bin/gzip, spawn
FileRead /lib64/libacl.so.1
FileRead /lib64/libselinux.so.1
FileRead /lib64/libc.so.6
FileRead /lib64/libpcre2-8.so.0
FileRead /lib64/libgcc_s.so.1
Spawn
Exec /bin/sh
FileRead /etc/nsswitch.conf
FileRead /etc/nsswitch.conf
FileRead /etc/passwd
FileRead /lib64/libtinfo.so.6
FileRead /etc/group
FileRead /lib64/libc.so.6
FileRead /lib64/libnss_systemd.so.2
FileRead /lib64/libm.so.6
NetConnect unix:/run/systemd/userdb/org.gnome.DisplayManager
NetConnect unix:/run/systemd/userdb/io.systemd.Machine
NetConnect unix:/run/systemd/userdb/io.systemd.Home
NetConnect unix:/run/systemd/userdb/io.systemd.DropIn
NetConnect unix:/run/systemd/userdb/io.systemd.DynamicUser
FileRead /proc/sys/kernel/random/boot_id
FileRead /proc/sys/kernel/random/boot_id
FileRead /etc/nsswitch.conf
FileRead /etc/nsswitch.conf
FileRead /etc/passwd
Exec /usr/bin/gzip
FileRead /lib64/libc.so.6
FileRead /etc/group
NetConnect unix:/run/systemd/userdb/org.gnome.DisplayManager
NetConnect unix:/run/systemd/userdb/io.systemd.Machine
NetConnect unix:/run/systemd/userdb/io.systemd.Home
NetConnect unix:/run/systemd/userdb/io.systemd.DropIn
NetConnect unix:/run/systemd/userdb/io.systemd.DynamicUser
FileRead data/config.txt
FileRead data/notes.txt

always: FileRead /etc/group
always: FileRead /etc/nsswitch.conf
always: FileRead /etc/passwd
always: FileRead /lib64/libacl.so.1
always: FileRead /lib64/libc.so.6
always: FileRead /lib64/libgcc_s.so.1
always: FileRead /lib64/libm.so.6
always: FileRead /lib64/libnss_systemd.so.2
always: FileRead /lib64/libpcre2-8.so.0
always: FileRead /lib64/libselinux.so.1
always: FileRead /lib64/libtinfo.so.6
always: FileRead /proc/sys/kernel/random/boot_id
always: FileRead data/config.txt
always: FileRead data/notes.txt
always: NetConnect unix:/run/systemd/userdb/io.systemd.DropIn
always: NetConnect unix:/run/systemd/userdb/io.systemd.DynamicUser
always: NetConnect unix:/run/systemd/userdb/io.systemd.Home
always: NetConnect unix:/run/systemd/userdb/io.systemd.Machine
always: NetConnect unix:/run/systemd/userdb/org.gnome.DisplayManager
always: Exec /bin/sh
always: Exec /usr/bin/gzip
always: Spawn

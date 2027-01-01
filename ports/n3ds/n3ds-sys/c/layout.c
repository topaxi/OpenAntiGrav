#include <stddef.h>
#include <sys/iosupport.h>
#include <sys/reent.h>

/* Where a device reads its own data from the calling thread's state. */
const size_t n3ds_sys_reent_device_data = offsetof(struct _reent, deviceData);

_Static_assert(offsetof(struct _reent, _errno) == 0, "errno moved");
_Static_assert(STD_MAX == 35, "device table size changed");
/* The order of `Devoptab` in src/abi.rs. */
_Static_assert(sizeof(devoptab_t) == 32 * sizeof(void *), "devoptab_t changed");
_Static_assert(offsetof(devoptab_t, dirStateSize) == 14 * sizeof(void *), "devoptab_t changed");
_Static_assert(offsetof(devoptab_t, dirnext_r) == 17 * sizeof(void *), "devoptab_t changed");
_Static_assert(offsetof(devoptab_t, deviceData) == 22 * sizeof(void *), "devoptab_t changed");
_Static_assert(offsetof(devoptab_t, rmdir_r) == 25 * sizeof(void *), "devoptab_t changed");
_Static_assert(offsetof(devoptab_t, lstat_r) == 26 * sizeof(void *), "devoptab_t changed");
_Static_assert(sizeof(__handle) == 3 * sizeof(void *), "__handle changed");

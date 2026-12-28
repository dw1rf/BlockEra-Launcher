#import <Network/Network.h>
#import <dispatch/dispatch.h>

// Return -1 if the system has not reported a network path within 100 ms.
int blockera_network_metered(void) {
    nw_path_monitor_t monitor = nw_path_monitor_create();
    dispatch_semaphore_t ready = dispatch_semaphore_create(0);
    __block int metered = -1;
    dispatch_queue_t queue = dispatch_queue_create("com.blockera.network", DISPATCH_QUEUE_SERIAL);
    nw_path_monitor_set_queue(monitor, queue);
    nw_path_monitor_set_update_handler(monitor, ^(nw_path_t path) {
        if (metered == -1) {
            metered = nw_path_is_constrained(path) || nw_path_is_expensive(path);
            dispatch_semaphore_signal(ready);
        }
    });
    nw_path_monitor_start(monitor);
    dispatch_time_t deadline = dispatch_time(DISPATCH_TIME_NOW, 100 * NSEC_PER_MSEC);
    long timeout = dispatch_semaphore_wait(ready, deadline);
    nw_path_monitor_cancel(monitor);
    return timeout ? -1 : metered;
}

/* SPDX-License-Identifier: GPL-2.0-only
 * Test-only CPUHP core oracle for the offline recheck (pin v7.3.9,
 * d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5).  The algorithmic fragments
 * are extracted from the frozen kernel/cpu.c: cpuhp_next_state,
 * cpuhp_reset_state, __cpuhp_invoke_callback_range,
 * cpuhp_invoke_callback_range, cpuhp_down_callbacks, cpuhp_cb_check and
 * cpuhp_store_callbacks.  The harness supplies the single-instance
 * callback invocation, per-CPU state, and a dynamic-state reserve stub;
 * it is not linked into the kernel.  The expected output independently
 * pins registration, callback-visible state and rollback ordering.
 */
#include <stdbool.h>
#include <stdio.h>
#define EAGAIN 11
#define EBUSY 16
#define EINVAL 22
#define ENOSPC 28
enum cpuhp_state { CPUHP_INVALID = -1, CPUHP_OFFLINE = 0, CPUHP_SLUB_DEAD = 10, CPUHP_BP_PREPARE_DYN = 61, CPUHP_AP_ONLINE_DYN = 191, CPUHP_ONLINE = 235 };
struct hlist_node { int unused; };
struct cpuhp_step {
    const char *name;
    struct { int (*single)(unsigned int); } startup, teardown;
    bool multi_instance;
    struct hlist_node list;
};
struct cpuhp_cpu_state {
    int state, target, fail;
    bool bringup, rollback, single;
    struct hlist_node *last;
};
static struct cpuhp_cpu_state states[4];
static struct cpuhp_step steps[CPUHP_ONLINE + 1];
static bool dying[4];
#define per_cpu_ptr(var, cpu) (&states[cpu])
#define set_cpu_dying(cpu, value) (dying[cpu] = (value))
#define cpu_dying(cpu) (dying[cpu])
#define pr_warn(...) do { } while (0)
#define pr_debug(...) do { } while (0)
#define WARN_ON(x) (x)
#define INIT_HLIST_HEAD(head) ((void)(head))
static struct cpuhp_step *cpuhp_get_step(int state) { return &steps[state]; }
static bool cpuhp_step_empty(bool bringup, struct cpuhp_step *step)
{
    return bringup ? !step->startup.single : !step->teardown.single;
}
static int cpuhp_invoke_callback(unsigned int cpu, enum cpuhp_state state,
                                 bool bringup, struct hlist_node *node,
                                 struct hlist_node **lastp)
{
    struct cpuhp_cpu_state *st = per_cpu_ptr(st, cpu);
    struct cpuhp_step *step = cpuhp_get_step(state);
    int (*cb)(unsigned int);
    (void)node; (void)lastp;
    if (st->fail == state) { st->fail = CPUHP_INVALID; return -EAGAIN; }
    if (cpuhp_step_empty(bringup, step)) return 0;
    cb = bringup ? step->startup.single : step->teardown.single;
    return cb ? cb(cpu) : 0;
}


static bool cpuhp_next_state(bool bringup,
			     enum cpuhp_state *state_to_run,
			     struct cpuhp_cpu_state *st,
			     enum cpuhp_state target)
{
	do {
		if (bringup) {
			if (st->state >= target)
				return false;

			*state_to_run = ++st->state;
		} else {
			if (st->state <= target)
				return false;

			*state_to_run = st->state--;
		}

		if (!cpuhp_step_empty(bringup, cpuhp_get_step(*state_to_run)))
			break;
	} while (true);

	return true;
}

static inline void
cpuhp_reset_state(int cpu, struct cpuhp_cpu_state *st,
		  enum cpuhp_state prev_state)
{
	bool bringup = !st->bringup;

	st->target = prev_state;

	/*
	 * Already rolling back. No need invert the bringup value or to change
	 * the current state.
	 */
	if (st->rollback)
		return;

	st->rollback = true;

	/*
	 * If we have st->last we need to undo partial multi_instance of this
	 * state first. Otherwise start undo at the previous state.
	 */
	if (!st->last) {
		if (st->bringup)
			st->state--;
		else
			st->state++;
	}

	st->bringup = bringup;
	if (cpu_dying(cpu) != !bringup)
		set_cpu_dying(cpu, !bringup);
}

static int __cpuhp_invoke_callback_range(bool bringup,
					 unsigned int cpu,
					 struct cpuhp_cpu_state *st,
					 enum cpuhp_state target,
					 bool nofail)
{
	enum cpuhp_state state;
	int ret = 0;

	while (cpuhp_next_state(bringup, &state, st, target)) {
		int err;

		err = cpuhp_invoke_callback(cpu, state, bringup, NULL, NULL);
		if (!err)
			continue;

		if (nofail) {
			pr_warn("CPU %u %s state %s (%d) failed (%d)\n",
				cpu, bringup ? "UP" : "DOWN",
				cpuhp_get_step(st->state)->name,
				st->state, err);
			ret = -1;
		} else {
			ret = err;
			break;
		}
	}

	return ret;
}

static inline int cpuhp_invoke_callback_range(bool bringup,
					      unsigned int cpu,
					      struct cpuhp_cpu_state *st,
					      enum cpuhp_state target)
{
	return __cpuhp_invoke_callback_range(bringup, cpu, st, target, false);
}

static int cpuhp_down_callbacks(unsigned int cpu, struct cpuhp_cpu_state *st,
				enum cpuhp_state target)
{
	enum cpuhp_state prev_state = st->state;
	int ret = 0;

	ret = cpuhp_invoke_callback_range(false, cpu, st, target);
	if (ret) {
		pr_debug("CPU DOWN failed (%d) CPU %u state %s (%d)\n",
			 ret, cpu, cpuhp_get_step(st->state)->name,
			 st->state);

		cpuhp_reset_state(cpu, st, prev_state);

		if (st->state < prev_state)
			WARN_ON(cpuhp_invoke_callback_range(true, cpu, st,
							    prev_state));
	}

	return ret;
}


static int cpuhp_reserve_state(enum cpuhp_state state) { (void)state; return -ENOSPC; }
static int cpuhp_cb_check(enum cpuhp_state state)
{
	if (state <= CPUHP_OFFLINE || state >= CPUHP_ONLINE)
		return -EINVAL;
	return 0;
}

static int cpuhp_store_callbacks(enum cpuhp_state state, const char *name,
				 int (*startup)(unsigned int cpu),
				 int (*teardown)(unsigned int cpu),
				 bool multi_instance)
{
	/* (Un)Install the callbacks for further cpu hotplug operations */
	struct cpuhp_step *sp;
	int ret = 0;

	/*
	 * If name is NULL, then the state gets removed.
	 *
	 * CPUHP_AP_ONLINE_DYN and CPUHP_BP_PREPARE_DYN are handed out on
	 * the first allocation from these dynamic ranges, so the removal
	 * would trigger a new allocation and clear the wrong (already
	 * empty) state, leaving the callbacks of the to be cleared state
	 * dangling, which causes wreckage on the next hotplug operation.
	 */
	if (name && (state == CPUHP_AP_ONLINE_DYN ||
		     state == CPUHP_BP_PREPARE_DYN)) {
		ret = cpuhp_reserve_state(state);
		if (ret < 0)
			return ret;
		state = ret;
	}
	sp = cpuhp_get_step(state);
	if (name && sp->name)
		return -EBUSY;

	sp->startup.single = startup;
	sp->teardown.single = teardown;
	sp->name = name;
	sp->multi_instance = multi_instance;
	INIT_HLIST_HEAD(&sp->list);
	return ret;
}

static int down10(unsigned int cpu)
{
    printf("down cpu=%u state=%d\n", cpu, states[cpu].state);
    return -EAGAIN;
}
static int up11(unsigned int cpu)
{
    printf("up cpu=%u state=%d\n", cpu, states[cpu].state);
    return 0;
}
static int up10(unsigned int cpu)
{
    printf("unexpected-up10 cpu=%u state=%d\n", cpu, states[cpu].state);
    return 0;
}
int main(void)
{
    states[0].state = CPUHP_ONLINE;
    states[0].target = CPUHP_ONLINE;
    states[0].bringup = false;
    states[0].fail = CPUHP_INVALID;
    int registered = cpuhp_store_callbacks(CPUHP_SLUB_DEAD, "slub", up10, down10, false);
    int duplicate = cpuhp_store_callbacks(CPUHP_SLUB_DEAD, "duplicate", up10, down10, false);
    int invalid = cpuhp_cb_check(CPUHP_OFFLINE);
    int next_registered = cpuhp_store_callbacks(CPUHP_SLUB_DEAD + 1, "next", up11, NULL, false);
    printf("register=%d duplicate=%d invalid=%d next=%d\n",
           registered, duplicate, invalid, next_registered);
    if (registered || duplicate != -EBUSY || invalid != -EINVAL || next_registered)
        return 2;
    int ret = cpuhp_down_callbacks(0, &states[0], CPUHP_OFFLINE);
    printf("ret=%d state=%d target=%d bringup=%d rollback=%d\n",
           ret, states[0].state, states[0].target, states[0].bringup,
           states[0].rollback);
    /* The first callback is the starting state itself, even on a
     * partial down transition. Reuse the registered failing callback. */
    states[0] = (struct cpuhp_cpu_state) {
        .state = CPUHP_SLUB_DEAD, .target = CPUHP_SLUB_DEAD, .fail = CPUHP_INVALID,
    };
    ret = cpuhp_down_callbacks(0, &states[0], CPUHP_OFFLINE);
    printf("start=10 ret=%d state=%d target=%d\n",
           ret, states[0].state, states[0].target);
    return 0;
}

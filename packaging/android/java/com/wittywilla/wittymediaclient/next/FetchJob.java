package com.wittywilla.wittymediaclient.next;

import android.app.ActivityManager;
import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.os.PersistableBundle;
import android.os.Process;

/**
 * Carries on with downloads while the app is closed: what waits in the queue, a show's next episodes and the removing of
 * watched ones. It runs in its own process, so the library it loads never meets the one a window made, and only while
 * the app's process isn't there, so only one of them writes the list. A turn the system cuts short is gone on with in the
 * next, from where each file got to.
 */
public final class FetchJob extends JobService {
    private static final int ID = 9;
    private static final String WIFI = "wifi";
    private static final long SOON = 15 * 60 * 1000;
    private static final long NOW_AND_THEN = 6 * 60 * 60 * 1000;

    private static native void run(Context context, String folder);

    /** What there is to do (from the library): something queued, or something to look after. */
    static void plan(Context context, boolean pending, boolean tend, boolean wifiOnly) {
        Context app = context.getApplicationContext();
        JobScheduler jobs = app.getSystemService(JobScheduler.class);
        if (!pending && !tend) {
            jobs.cancel(ID);
            return;
        }
        long every = pending ? SOON : NOW_AND_THEN;
        JobInfo there = jobs.getPendingJob(ID);
        // Planned once: planning it again would start the wait over.
        if (there != null && there.getIntervalMillis() == every && there.getExtras().getBoolean(WIFI) == wifiOnly) {
            return;
        }
        PersistableBundle what = new PersistableBundle();
        what.putBoolean(WIFI, wifiOnly);
        jobs.schedule(new JobInfo.Builder(ID, new ComponentName(app, FetchJob.class))
                .setPeriodic(every)
                .setRequiredNetworkType(wifiOnly ? JobInfo.NETWORK_TYPE_UNMETERED : JobInfo.NETWORK_TYPE_ANY)
                .setExtras(what)
                .setPersisted(true)
                .build());
    }

    /** The app is starting and takes the downloads over (from {@link Main}, before the library opens the list). */
    static void stop(Context app) {
        String job = app.getPackageName() + ":fetch";
        for (ActivityManager.RunningAppProcessInfo one
                : app.getSystemService(ActivityManager.class).getRunningAppProcesses()) {
            if (one.processName.equals(job)) {
                Process.killProcess(one.pid);
            }
        }
    }

    @Override
    public boolean onStartJob(JobParameters asked) {
        if (appIsThere()) {
            return false;
        }
        new Thread(() -> {
            System.loadLibrary("witty_client");
            run(getApplicationContext(), getFilesDir().getPath());
            jobFinished(asked, false);
        }, "witty-fetch-job").start();
        return true;
    }

    /** Out of time, or the Wi-Fi went: the process ends here, and what came stays for the next turn. */
    @Override
    public boolean onStopJob(JobParameters asked) {
        Process.killProcess(Process.myPid());
        return false;
    }

    /**
     * Whether the app's own process has the downloads. One the system only keeps in memory, after the app was swiped
     * away, is ended.
     */
    private boolean appIsThere() {
        ActivityManager system = getSystemService(ActivityManager.class);
        for (ActivityManager.RunningAppProcessInfo one : system.getRunningAppProcesses()) {
            if (one.processName.equals(getPackageName())) {
                if (one.importance < ActivityManager.RunningAppProcessInfo.IMPORTANCE_CACHED
                        || !system.getAppTasks().isEmpty()) {
                    return true;
                }
                Process.killProcess(one.pid);
            }
        }
        return false;
    }
}

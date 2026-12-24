package com.wittywilla.wittymediaclient.next;

import android.app.ActivityManager;
import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.content.pm.PackageManager;

/**
 * Asks the saved servers what is new while the app is closed, with no push service of anybody's. It runs in its own
 * process, so the library it loads never meets the one a window made. The system chooses the moment, and no closer
 * together than a quarter of an hour.
 */
public final class NotesJob extends JobService {
    private static final int ID = 7;

    static void plan(Context app) {
        // A television shows none of the system's notices.
        if (app.getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK)) {
            return;
        }
        JobScheduler jobs = app.getSystemService(JobScheduler.class);
        // Planned once: planning it again would start the wait over each time the app is opened.
        if (jobs.getPendingJob(ID) != null) {
            return;
        }
        jobs.schedule(new JobInfo.Builder(ID, new ComponentName(app, NotesJob.class))
                .setPeriodic(15 * 60 * 1000)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(true)
                .build());
    }

    @Override
    public boolean onStartJob(JobParameters asked) {
        if (onScreen()) {
            return false;
        }
        new Thread(() -> {
            System.loadLibrary("witty_client");
            Notices.check(getApplicationContext(), getFilesDir().getPath());
            jobFinished(asked, false);
        }, "witty-notes-job").start();
        return true;
    }

    /** It only asks and shows, within a set time: cut short, the next turn does it. */
    @Override
    public boolean onStopJob(JobParameters asked) {
        return false;
    }

    /** The app asks for itself while it is in front or playing. */
    private boolean onScreen() {
        for (ActivityManager.RunningAppProcessInfo one
                : getSystemService(ActivityManager.class).getRunningAppProcesses()) {
            if (one.processName.equals(getPackageName())) {
                return one.importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_VISIBLE;
            }
        }
        return false;
    }
}

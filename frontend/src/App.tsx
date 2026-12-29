import { useEffect, useState } from 'react';
import { AuthPanel } from './features/auth/AuthPanel';
import { CurriculumPanel } from './features/curriculum/CurriculumPanel';
import { KnowledgePanel } from './features/knowledge/KnowledgePanel';
import { Material } from './features/knowledge/Material';
import { MasteryPanel } from './features/mastery/MasteryPanel';
import { ExercisePanel } from './features/practice/ExercisePanel';
import { SessionPanel } from './features/practice/SessionPanel';
import { checkHealth } from './health';

type HealthStatus = 'checking' | 'ready' | 'unavailable';

const statusText: Record<HealthStatus, string> = {
  checking: 'Checking connection…',
  ready: 'Application is running',
  unavailable: 'Application is unavailable',
};

export function App() {
  const [status, setStatus] = useState<HealthStatus>('checking');
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    void checkHealth(controller.signal)
      .then((ready) => {
        if (!controller.signal.aborted)
          setStatus(ready ? 'ready' : 'unavailable');
      })
      .catch(() => {
        if (!controller.signal.aborted) setStatus('unavailable');
      });
    return () => controller.abort();
  }, [attempt]);

  function refresh() {
    setStatus('checking');
    setAttempt((previous) => previous + 1);
  }

  return (
    <div className="app-shell">
      <a className="skip-link" href="#overview">
        Skip to content
      </a>
      <header className="shell-header">
        <a href="/" className="wordmark">
          Skillkeeper<span aria-hidden="true">.</span>
        </a>
      </header>
      <main id="overview" className="overview" tabIndex={-1}>
        <h1>Welcome to Skillkeeper</h1>
        <p className="intro">
          A space to learn, practice and grow at your own pace.
        </p>
        <section className="status-card" aria-labelledby="status-heading">
          <h2 id="status-heading">Application status</h2>
          <p role="status" className={`status status--${status}`}>
            <span className="indicator" aria-hidden="true" />
            {statusText[status]}
          </p>
          {status === 'unavailable' && (
            <p className="status-detail">
              Check your server connection, then try again.
            </p>
          )}
          <button
            type="button"
            onClick={refresh}
            disabled={status === 'checking'}
          >
            {status === 'unavailable' ? 'Try again' : 'Refresh status'}
          </button>
        </section>
        <AuthPanel>
          {(account) => (
            <>
              <a className="quick-link" href="#quick-capture">
                Quick capture
              </a>
              <CurriculumPanel
                key={account.userId}
                account={account}
                detail={(competency, setDraft) => (
                  <>
                    <MasteryPanel
                      csrfToken={account.csrfToken}
                      competency={competency}
                      setDraft={setDraft}
                    />
                    <Material competencyId={competency.id} />
                  </>
                )}
              >
                {(competencies) => (
                  <>
                    <KnowledgePanel
                      account={account}
                      competencies={competencies}
                    />
                    <SessionPanel account={account} competencies={competencies}>
                      {(session) => (
                        <ExercisePanel
                          account={account}
                          competencies={competencies}
                          session={session}
                        />
                      )}
                    </SessionPanel>
                  </>
                )}
              </CurriculumPanel>
            </>
          )}
        </AuthPanel>
      </main>
    </div>
  );
}

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use futures_util::future::BoxFuture;

pub use super::domain::{FirstSteps, Person, Step};
use crate::kernel::{Actor, Result, UserId};

pub trait PeopleStore: Send + Sync {
    fn upsert<'a>(&'a self, person: &'a Person) -> BoxFuture<'a, anyhow::Result<()>>;
    fn many<'a>(&'a self, ids: &'a [UserId]) -> BoxFuture<'a, anyhow::Result<Vec<Person>>>;
    /// Fills in a step, unless it already is.
    fn reach<'a>(&'a self, user: UserId, app: &'a str, step: Step) -> BoxFuture<'a, anyhow::Result<()>>;
    fn first_steps(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<FirstSteps>>;
    fn close_first_steps(&self, user: UserId) -> BoxFuture<'_, anyhow::Result<()>>;
}

pub struct People {
    store: Arc<dyn PeopleStore>,
    /// People already saved as they are now, to spare a write per request.
    seen: Mutex<HashSet<(UserId, String, String)>>,
    /// Steps already filled in, for the same reason.
    reached: Mutex<HashSet<(UserId, std::mem::Discriminant<Step>)>>,
}

impl People {
    pub fn new(store: Arc<dyn PeopleStore>) -> Self {
        Self {
            store,
            seen: Mutex::default(),
            reached: Mutex::default(),
        }
    }

    /// Records the actor's current name and address.
    pub async fn remember(&self, actor: &Actor) -> Result<()> {
        let key = (actor.user, actor.display_name.clone(), actor.email.clone());
        if self.seen.lock().expect("people lock").contains(&key) {
            return Ok(());
        }
        let person = Person {
            id: actor.user,
            display_name: actor.display_name.clone(),
            email: actor.email.clone(),
        };
        self.store.upsert(&person).await?;
        let mut seen = self.seen.lock().expect("people lock");
        if seen.len() > 50_000 {
            seen.clear();
        }
        seen.insert(key);
        Ok(())
    }

    /// Notes a first step an app took for the actor. Nothing if they did it themselves.
    pub async fn reached(&self, actor: &Actor, step: Step) -> Result<()> {
        let Some(app) = &actor.agent else { return Ok(()) };
        let key = (actor.user, std::mem::discriminant(&step));
        if self.reached.lock().expect("steps lock").contains(&key) {
            return Ok(());
        }
        self.store.reach(actor.user, app, step).await?;
        let mut reached = self.reached.lock().expect("steps lock");
        if reached.len() > 50_000 {
            reached.clear();
        }
        reached.insert(key);
        Ok(())
    }

    pub async fn first_steps(&self, actor: &Actor) -> Result<FirstSteps> {
        Ok(self.store.first_steps(actor.user).await?)
    }

    /// Puts the list of first steps away for good.
    pub async fn close_first_steps(&self, actor: &Actor) -> Result<()> {
        Ok(self.store.close_first_steps(actor.user).await?)
    }

    /// The people with these ids; anyone unknown gets a placeholder.
    pub async fn many(&self, ids: impl IntoIterator<Item = UserId>) -> Result<HashMap<UserId, Person>> {
        let ids: Vec<UserId> = ids.into_iter().collect::<HashSet<_>>().into_iter().collect();
        let found = if ids.is_empty() { Vec::new() } else { self.store.many(&ids).await? };
        let mut people: HashMap<UserId, Person> = found.into_iter().map(|person| (person.id, person)).collect();
        for id in ids {
            people.entry(id).or_insert_with(|| Person::unknown(id));
        }
        Ok(people)
    }

    pub async fn one(&self, id: UserId) -> Result<Person> {
        Ok(self.many([id]).await?.remove(&id).unwrap_or_else(|| Person::unknown(id)))
    }
}

//! Java's reference types as translated content holds them: arrays, lists, maps and string builders that alias as
//! Java's do and fault where Java throws. What the JDK defines (hash iteration order, number parsing, string
//! conversion) comes from `fastrsc-java`.

use crate::cx::Cx;
use crate::fault::{Fault, Result, Throwable};
use fastrsc_java::JavaHash;
use std::cell::RefCell;
use std::future::Future;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// A script's future: what an `async` trigger method returns through a trait object.
pub type ScriptFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + 'a>>;

/// A Java lambda with no argument (`Runnable`, `Supplier`), run with the context of its caller.
pub type Fn0<R> = Rc<dyn Fn(&Cx) -> Result<R>>;
/// A Java lambda of one argument (`Consumer`, `Function`, `Predicate`).
pub type Fn1<A, R> = Rc<dyn Fn(&Cx, A) -> Result<R>>;
/// A Java lambda of two arguments (`BiConsumer`, `BiFunction`, `Comparator`).
pub type Fn2<A, B, R> = Rc<dyn Fn(&Cx, A, B) -> Result<R>>;

/// A dereference: the value, or the `NullPointerException` Java throws on `null`.
pub fn nn<T: Clone>(x: &Option<T>) -> Result<T> {
    x.clone().ok_or_else(Fault::null)
}

/// A waiting method called where no script runs (a `block*` method, an event's body): it runs to its end at once,
/// each `delay` returning as it is reached. A wait it cannot skip is the `IllegalStateException` of `Script.pause`
/// outside its own script.
pub fn detached<T>(future: impl Future<Output = Result<T>>) -> Result<T> {
    let future = pin!(future);
    match future.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(r) => r,
        Poll::Pending => Err(Fault::with(Throwable::IllegalStateException, "paused from outside its own script")),
    }
}

/// A container's storage and the region it was made in, whose objects it may hold without pinning it
/// ([`crate::regions`]).
#[derive(Debug)]
pub struct Tagged<V> {
    region: u64,
    cell: RefCell<V>,
}

impl<V> Tagged<V> {
    fn new(value: V) -> Tagged<V> {
        Tagged { region: crate::regions::current(), cell: RefCell::new(value) }
    }

    /// The storage, for a write of values into it: of `plain` ones, which pin nothing.
    fn written(&self, plain: bool) -> std::cell::RefMut<'_, V> {
        if !plain {
            crate::regions::written(self.region);
        }
        self.cell.borrow_mut()
    }
}

/// Whether a `T` holds no object content made, so that storing one keeps no region's objects: a primitive, a
/// string, an array or list of them, or a player or NPC, which the engine names.
fn plain<T: 'static>() -> bool {
    use crate::api::model::entity::npc::npc::Npc;
    use crate::api::model::entity::player::player::Player;
    use std::any::TypeId;
    let t = TypeId::of::<T>();
    [
        TypeId::of::<()>(),
        TypeId::of::<bool>(),
        TypeId::of::<char>(),
        TypeId::of::<i8>(),
        TypeId::of::<i16>(),
        TypeId::of::<i32>(),
        TypeId::of::<i64>(),
        TypeId::of::<f32>(),
        TypeId::of::<f64>(),
        TypeId::of::<String>(),
        TypeId::of::<Option<bool>>(),
        TypeId::of::<Option<i32>>(),
        TypeId::of::<Option<i64>>(),
        TypeId::of::<Option<String>>(),
        TypeId::of::<Arr<i32>>(),
        TypeId::of::<Arr<String>>(),
        TypeId::of::<Arr<Option<String>>>(),
        TypeId::of::<List<i32>>(),
        TypeId::of::<List<String>>(),
        TypeId::of::<Player>(),
        TypeId::of::<Npc>(),
        TypeId::of::<Option<Player>>(),
        TypeId::of::<Option<Npc>>(),
    ]
    .contains(&t)
}

impl<V> std::ops::Deref for Tagged<V> {
    type Target = RefCell<V>;

    fn deref(&self) -> &RefCell<V> {
        &self.cell
    }
}

/// A field of a plugin instance or of a class's statics: read by copy, written whole.
#[derive(Debug)]
pub struct Field<T>(Tagged<T>);

impl<T: Default> Default for Field<T> {
    fn default() -> Field<T> {
        Field(Tagged::new(T::default()))
    }
}

impl<T: Clone + 'static> Field<T> {
    pub fn new(value: T) -> Field<T> {
        Field(Tagged::new(value))
    }

    pub fn get(&self) -> T {
        self.0.borrow().clone()
    }

    pub fn set(&self, value: T) {
        *self.0.written(plain::<T>()) = value;
    }
}

fn index(i: i32, len: usize, kind: Throwable) -> Result<usize> {
    if i < 0 || i as usize >= len {
        return Err(Fault::with(kind, format!("Index {i} out of bounds for length {len}")));
    }
    Ok(i as usize)
}

/// A Java array: fixed length, shared by reference.
#[derive(Debug)]
pub struct Arr<T>(Rc<Tagged<Vec<T>>>);

impl<T> Clone for Arr<T> {
    fn clone(&self) -> Arr<T> {
        Arr(self.0.clone())
    }
}

impl<T> PartialEq for Arr<T> {
    /// `==` on arrays is identity.
    fn eq(&self, other: &Arr<T>) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: Clone + 'static> Arr<T> {
    /// A copy whose elements may be `null`.
    pub fn some(&self) -> Arr<Option<T>> {
        Arr::from_vec(self.to_vec().into_iter().map(Some).collect())
    }

    pub fn from_vec(v: Vec<T>) -> Arr<T> {
        Arr(Rc::new(Tagged::new(v)))
    }

    pub fn of(v: &[T]) -> Arr<T> {
        Arr::from_vec(v.to_vec())
    }

    /// `new T[n]`, every element `fill`: `NegativeArraySizeException` below zero.
    pub fn filled(n: i32, fill: T) -> Result<Arr<T>> {
        if n < 0 {
            return Err(Fault::with(Throwable::NegativeArraySizeException, n.to_string()));
        }
        Ok(Arr::from_vec(vec![fill; n as usize]))
    }

    pub fn len(&self) -> i32 {
        self.0.borrow().len() as i32
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    pub fn get(&self, i: i32) -> Result<T> {
        let v = self.0.borrow();
        Ok(v[index(i, v.len(), Throwable::ArrayIndexOutOfBoundsException)?].clone())
    }

    pub fn set(&self, i: i32, value: T) -> Result<()> {
        let mut v = self.0.written(plain::<T>());
        let at = index(i, v.len(), Throwable::ArrayIndexOutOfBoundsException)?;
        v[at] = value;
        Ok(())
    }

    /// The elements as they are now: what a `for` over the array walks.
    pub fn to_vec(&self) -> Vec<T> {
        self.0.borrow().clone()
    }

    /// `Arrays.asList`: a list over this array's storage.
    pub fn as_list(&self) -> List<T> {
        List(self.0.clone())
    }

    /// `Arrays.copyOfRange`.
    pub fn copy_of_range(&self, from: i32, to: i32) -> Result<Arr<T>>
    where
        T: Default,
    {
        self.copy_of_range_or(from, to, || Ok(T::default()))
    }

    /// `Arrays.copyOfRange` of an array whose elements are never null, which has nothing to pad with: a range
    /// that ends past the array is not built.
    pub fn copy_of_range_present(&self, from: i32, to: i32) -> Result<Arr<T>> {
        self.copy_of_range_or(from, to, || {
            Err(Fault::not_built("Arrays.copyOfRange past the end of an array whose elements are never null"))
        })
    }

    fn copy_of_range_or(&self, from: i32, to: i32, pad: impl Fn() -> Result<T>) -> Result<Arr<T>> {
        let v = self.0.borrow();
        if from > to {
            return Err(Fault::with(Throwable::IllegalArgumentException, format!("{from} > {to}")));
        }
        let start = index(from, v.len() + 1, Throwable::ArrayIndexOutOfBoundsException)?;
        (start..to as usize)
            .map(|i| v.get(i).cloned().map_or_else(&pad, Ok))
            .collect::<Result<Vec<T>>>()
            .map(Arr::from_vec)
    }
}

/// `new T[]{a, b}`.
#[macro_export]
macro_rules! arr {
    ($($x:expr),* $(,)?) => { $crate::lang::Arr::from_vec(vec![$($x),*]) };
}

/// A `java.util.List` (an `ArrayList`), shared by reference.
#[derive(Debug)]
pub struct List<T>(Rc<Tagged<Vec<T>>>);

impl<T> Clone for List<T> {
    fn clone(&self) -> List<T> {
        List(self.0.clone())
    }
}

impl<T> Default for List<T> {
    fn default() -> List<T> {
        List(Rc::new(Tagged::new(Vec::new())))
    }
}

impl<T> PartialEq for List<T> {
    fn eq(&self, other: &List<T>) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: Clone + 'static> List<T> {
    pub fn new() -> List<T> {
        List::default()
    }

    pub fn from_vec(v: Vec<T>) -> List<T> {
        List(Rc::new(Tagged::new(v)))
    }

    pub fn size(&self) -> i32 {
        self.0.borrow().len() as i32
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    pub fn get(&self, i: i32) -> Result<T> {
        let v = self.0.borrow();
        Ok(v[index(i, v.len(), Throwable::IndexOutOfBoundsException)?].clone())
    }

    pub fn add(&self, value: T) -> bool {
        self.0.written(plain::<T>()).push(value);
        true
    }

    pub fn add_at(&self, i: i32, value: T) -> Result<()> {
        let mut v = self.0.written(plain::<T>());
        let at = index(i, v.len() + 1, Throwable::IndexOutOfBoundsException)?;
        v.insert(at, value);
        Ok(())
    }

    pub fn set(&self, i: i32, value: T) -> Result<T> {
        let mut v = self.0.written(plain::<T>());
        let at = index(i, v.len(), Throwable::IndexOutOfBoundsException)?;
        Ok(std::mem::replace(&mut v[at], value))
    }

    pub fn remove_at(&self, i: i32) -> Result<T> {
        let mut v = self.0.borrow_mut();
        let at = index(i, v.len(), Throwable::IndexOutOfBoundsException)?;
        Ok(v.remove(at))
    }

    pub fn add_all(&self, other: &List<T>) -> bool {
        let more = other.to_vec();
        self.0.written(plain::<T>()).extend(more.iter().cloned());
        !more.is_empty()
    }

    /// `Collections.addAll(list, elements...)`.
    pub fn add_each(&self, elements: &[T]) -> bool {
        self.0.written(plain::<T>()).extend(elements.iter().cloned());
        !elements.is_empty()
    }

    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    pub fn to_vec(&self) -> Vec<T> {
        self.0.borrow().clone()
    }

    /// `toArray`: a new array of the elements.
    pub fn to_array(&self) -> Arr<T> {
        Arr::from_vec(self.to_vec())
    }

    /// `toArray(a)` (AbstractCollection.java, `toArray(T[])`): where `a` is long enough the elements are copied into
    /// it, and a null put after the last where it is longer; a shorter `a` is left as it is. What it returns is a
    /// copy of the elements, which content only reads.
    pub fn to_array_into<V: From<T> + Clone + 'static>(&self, a: &Arr<Option<V>>) -> Arr<T> {
        let v = self.to_vec();
        if a.len() as usize >= v.len() {
            let mut into = a.0.written(plain::<Option<V>>());
            for (at, x) in v.iter().enumerate() {
                into[at] = Some(V::from(x.clone()));
            }
            if into.len() > v.len() {
                into[v.len()] = None;
            }
        }
        Arr::from_vec(v)
    }

    /// `Collections.rotate`.
    pub fn rotate(&self, distance: i32) {
        let mut v = self.0.borrow_mut();
        if !v.is_empty() {
            let by = distance.rem_euclid(v.len() as i32) as usize;
            v.rotate_right(by);
        }
    }

    pub fn remove_if(&self, mut test: impl FnMut(&T) -> Result<bool>) -> Result<bool> {
        let before = self.to_vec();
        let mut kept = Vec::with_capacity(before.len());
        for x in &before {
            if !test(x)? {
                kept.push(x.clone());
            }
        }
        let removed = kept.len() != before.len();
        *self.0.borrow_mut() = kept;
        Ok(removed)
    }
}

impl<T: Clone + PartialEq> List<T> {
    pub fn contains(&self, value: &T) -> bool {
        self.0.borrow().contains(value)
    }

    pub fn index_of(&self, value: &T) -> i32 {
        self.0.borrow().iter().position(|x| x == value).map_or(-1, |i| i as i32)
    }

    /// `remove(Object)`: the first equal element.
    pub fn remove(&self, value: &T) -> bool {
        let mut v = self.0.borrow_mut();
        match v.iter().position(|x| x == value) {
            Some(i) => {
                v.remove(i);
                true
            }
            None => false,
        }
    }
}

impl<T: Clone + Ord> List<T> {
    /// `Collections.sort`, by the natural order.
    pub fn sort(&self) {
        self.0.borrow_mut().sort();
    }
}

impl<T: Clone + 'static> List<T> {
    /// `Collections.sort` by a `compareTo` the content wrote: Java's `TimSort`, comparison for comparison, so a
    /// comparator that is no total order gives Java's order, or Java's `IllegalArgumentException`. The first fault
    /// a comparison raises ends the sort and is returned, the list in the order the sort had reached.
    pub fn sort_by(&self, mut compare: impl FnMut(&T, &T) -> Result<i32>) -> Result<()> {
        let mut items = self.to_vec();
        let sorted = fastrsc_java::tim_sort::sort(&mut items, &mut compare);
        *self.0.borrow_mut() = items;
        match sorted {
            Ok(()) => Ok(()),
            Err(fastrsc_java::tim_sort::SortError::Compare(f)) => Err(f),
            Err(fastrsc_java::tim_sort::SortError::Contract) => {
                Err(Fault::with(Throwable::IllegalArgumentException, fastrsc_java::tim_sort::CONTRACT))
            }
        }
    }

    /// The elements of `List.subList(from, to)`, for a caller that only reads them: a copy, not Java's view.
    pub fn sub_list(&self, from: i32, to: i32) -> Result<List<T>> {
        let v = self.0.borrow();
        if from < 0 || to as i64 > v.len() as i64 || from > to {
            return Err(Fault::with(
                Throwable::IndexOutOfBoundsException,
                format!("fromIndex: {from}, toIndex: {to}, size: {}", v.len()),
            ));
        }
        Ok(List::from_vec(v[from as usize..to as usize].to_vec()))
    }
}

/// `List.of`, `Arrays.asList`, `Lists.newArrayList`.
#[macro_export]
macro_rules! list {
    ($($x:expr),* $(,)?) => { $crate::lang::List::from_vec(vec![$($x),*]) };
}

enum Table<K, V> {
    Hash(fastrsc_java::HashMap<K, V>),
    Linked(fastrsc_java::LinkedHashMap<K, V>),
    /// A `HashMap` subclass that holds each key as `key` makes it, whatever form a caller looks it up, puts or
    /// removes it by (the engine's `PacketFilter.Holds`).
    Keyed(fastrsc_java::HashMap<K, V>, fn(&K) -> K),
}

impl<K: JavaHash, V> Table<K, V> {
    fn map(&self) -> &fastrsc_java::HashMap<K, V> {
        match self {
            Table::Hash(m) | Table::Keyed(m, _) => m,
            Table::Linked(m) => m,
        }
    }

    fn map_mut(&mut self) -> &mut fastrsc_java::HashMap<K, V> {
        match self {
            Table::Hash(m) | Table::Keyed(m, _) => m,
            Table::Linked(m) => m,
        }
    }

    /// The key as the map holds it: none where it is held as given.
    fn held(&self, key: &K) -> Option<K> {
        match self {
            Table::Keyed(_, f) => Some(f(key)),
            _ => None,
        }
    }
}

/// A `java.util.Map`, shared by reference: a `HashMap` iterates in the JDK's order, a `LinkedHashMap` (and Guava's
/// `ImmutableMap`) in insertion order.
pub struct Map<K, V>(Rc<Tagged<Table<K, V>>>);

impl<K, V> Clone for Map<K, V> {
    fn clone(&self) -> Map<K, V> {
        Map(self.0.clone())
    }
}

impl<K, V> PartialEq for Map<K, V> {
    fn eq(&self, other: &Map<K, V>) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<K, V> std::fmt::Debug for Map<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Map")
    }
}

impl<K: JavaHash + Clone + 'static, V: Clone + 'static> Map<K, V> {
    /// `new HashMap<>()`.
    pub fn hash() -> Map<K, V> {
        Map(Rc::new(Tagged::new(Table::Hash(fastrsc_java::HashMap::new()))))
    }

    /// `new LinkedHashMap<>()`.
    pub fn linked() -> Map<K, V> {
        Map(Rc::new(Tagged::new(Table::Linked(fastrsc_java::LinkedHashMap::new()))))
    }

    /// A `HashMap` subclass that holds each key as `key` makes it, of `entries` already so held.
    pub fn keyed(entries: Vec<(K, V)>, key: fn(&K) -> K) -> Map<K, V> {
        let mut m = fastrsc_java::HashMap::new();
        for (k, v) in entries {
            m.put(k, v);
        }
        Map(Rc::new(Tagged::new(Table::Keyed(m, key))))
    }

    pub fn put(&self, key: K, value: V) -> Option<V> {
        let mut t = self.0.written(plain::<K>() && plain::<V>());
        let key = t.held(&key).unwrap_or(key);
        t.map_mut().put(key, value)
    }

    /// `Map.ofEntries`: a `HashMap` of them.
    pub fn of_entries(entries: Vec<(K, V)>) -> Map<K, V> {
        let map = Map::hash();
        for (k, v) in entries {
            map.put(k, v);
        }
        map
    }

    /// `ImmutableMap.Builder.put` and the double-brace initializers: `put`, then the map again.
    pub fn with(self, key: K, value: V) -> Map<K, V> {
        self.put(key, value);
        self
    }

    pub fn get(&self, key: &K) -> Option<V> {
        let t = self.0.borrow();
        match t.held(key) {
            Some(k) => t.map().get(&k).cloned(),
            None => t.map().get(key).cloned(),
        }
    }

    pub fn get_or_default(&self, key: &K, default: V) -> V {
        self.get(key).unwrap_or(default)
    }

    pub fn contains_key(&self, key: &K) -> bool {
        let t = self.0.borrow();
        match t.held(key) {
            Some(k) => t.map().contains_key(&k),
            None => t.map().contains_key(key),
        }
    }

    pub fn remove(&self, key: &K) -> Option<V> {
        let mut t = self.0.borrow_mut();
        match t.held(key) {
            Some(k) => t.map_mut().remove(&k),
            None => t.map_mut().remove(key),
        }
    }

    pub fn size(&self) -> i32 {
        self.0.borrow().map().len() as i32
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().map().is_empty()
    }

    /// `entrySet()` as it iterates now.
    pub fn entries(&self) -> Vec<(K, V)> {
        self.0.borrow().map().iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// `keySet()` as it iterates now.
    pub fn keys(&self) -> Vec<K> {
        self.0.borrow().map().keys().cloned().collect()
    }

    /// `values()` as they iterate now.
    /// `Map.forEach`: each entry in the map's iteration order, as it stood at the call.
    pub fn for_each(&self, mut f: impl FnMut(K, V) -> Result<()>) -> Result<()> {
        for (k, v) in self.entries() {
            f(k, v)?;
        }
        Ok(())
    }

    /// `AbstractMap.equals`: the same keys, each with an equal value.
    pub fn equals_map(&self, other: &Map<K, V>) -> bool
    where
        V: PartialEq,
    {
        self.size() == other.size() && self.entries().into_iter().all(|(k, v)| other.get(&k) == Some(v))
    }

    pub fn values(&self) -> Vec<V> {
        self.0.borrow().map().values().cloned().collect()
    }
}

/// A `java.util.HashSet`, shared by reference, iterating in the JDK's order.
pub struct Set<T>(Rc<Tagged<fastrsc_java::HashSet<T>>>);

impl<T> Clone for Set<T> {
    fn clone(&self) -> Set<T> {
        Set(self.0.clone())
    }
}

impl<T> std::fmt::Debug for Set<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Set")
    }
}

impl<T: JavaHash + Clone + 'static> Set<T> {
    pub fn hash() -> Set<T> {
        Set(Rc::new(Tagged::new(fastrsc_java::HashSet::new())))
    }

    pub fn add(&self, value: T) -> bool {
        self.0.written(plain::<T>()).add(value)
    }

    pub fn contains(&self, value: &T) -> bool {
        self.0.borrow().contains(value)
    }

    pub fn remove(&self, value: &T) -> bool {
        self.0.borrow_mut().remove(value)
    }

    pub fn size(&self) -> i32 {
        self.0.borrow().len() as i32
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    pub fn to_vec(&self) -> Vec<T> {
        self.0.borrow().iter().cloned().collect()
    }

    /// `new HashSet<>(collection)`: each element added in the collection's order.
    pub fn from_vec(items: Vec<T>) -> Set<T> {
        let set = Set::hash();
        for item in items {
            set.add(item);
        }
        set
    }

    /// `toArray`: the elements in the set's iteration order.
    pub fn to_array(&self) -> Arr<T> {
        Arr::from_vec(self.to_vec())
    }

    /// `containsAll`.
    pub fn contains_all(&self, items: Vec<T>) -> bool {
        items.iter().all(|x| self.contains(x))
    }
}

/// What Java's string conversion (`String.valueOf`, `+`, `StringBuilder.append`) makes of a value.
/// A value for a local that Java declares with none and assigns in a `try` before any read: Rust cannot see that
/// assignment through the block the `try` became, so the local starts as this, which nothing reads.
pub trait Unset {
    fn unset() -> Self;
}

macro_rules! unset_as_default {
    ($($t:ty),*) => {
        $(impl Unset for $t {
            fn unset() -> $t {
                <$t>::default()
            }
        })*
    };
}

unset_as_default!(bool, char, i8, i16, i32, i64, f32, f64, String);

impl<T> Unset for Option<T> {
    fn unset() -> Option<T> {
        None
    }
}

impl<T> Unset for List<T> {
    fn unset() -> List<T> {
        List::default()
    }
}

impl<T: crate::handle::HandleType> Unset for T {
    fn unset() -> T {
        T::of(crate::handle::Handle::UNSET)
    }
}

pub fn unset<T: Unset>() -> T {
    T::unset()
}

pub trait JavaDisplay {
    fn java_string(&self) -> String;
}

macro_rules! display_as_rust {
    ($($t:ty),*) => {$(
        impl JavaDisplay for $t {
            fn java_string(&self) -> String {
                self.to_string()
            }
        }
    )*};
}

display_as_rust!(i8, i16, i32, i64, bool, char, str, String);

impl JavaDisplay for f64 {
    fn java_string(&self) -> String {
        fastrsc_java::decimal::double_to_string(*self)
    }
}

impl JavaDisplay for f32 {
    fn java_string(&self) -> String {
        fastrsc_java::decimal::float_to_string(*self)
    }
}

/// `AbstractCollection.toString`: the elements in iteration order between brackets, a comma and a space apart.
fn collection_string<T: JavaDisplay>(items: Vec<T>) -> String {
    format!("[{}]", items.iter().map(JavaDisplay::java_string).collect::<Vec<_>>().join(", "))
}

/// `Arrays.toString` of an array that is not null.
impl<T: JavaDisplay + Clone + 'static> JavaDisplay for Arr<T> {
    fn java_string(&self) -> String {
        collection_string(self.to_vec())
    }
}

/// A map's entry: `key=value`.
impl<K: JavaDisplay, V: JavaDisplay> JavaDisplay for (K, V) {
    fn java_string(&self) -> String {
        format!("{}={}", self.0.java_string(), self.1.java_string())
    }
}

/// The elements of a collection Java allows nulls in, for a new one whose elements are never null: the
/// `NullPointerException` their first use would be, raised where the new collection is made.
pub fn present<T>(items: Vec<Option<T>>) -> Result<Vec<T>> {
    items.into_iter().map(|x| x.ok_or_else(Fault::null)).collect()
}

impl<T: JavaDisplay + Clone + 'static> JavaDisplay for List<T> {
    fn java_string(&self) -> String {
        collection_string(self.to_vec())
    }
}

impl<T: JavaDisplay + JavaHash + Clone + 'static> JavaDisplay for Set<T> {
    fn java_string(&self) -> String {
        collection_string(self.to_vec())
    }
}

impl<T: JavaDisplay + ?Sized> JavaDisplay for &T {
    fn java_string(&self) -> String {
        (**self).java_string()
    }
}

impl<T: JavaDisplay> JavaDisplay for Option<T> {
    /// A `null` reads "null".
    fn java_string(&self) -> String {
        match self {
            Some(x) => x.java_string(),
            None => "null".to_string(),
        }
    }
}

/// `String.valueOf(x)`.
pub fn jstr(x: impl JavaDisplay) -> String {
    x.java_string()
}

/// A `StringBuilder`, shared by reference.
#[derive(Clone, Debug, Default)]
pub struct StringBuilder(Rc<RefCell<String>>);

impl StringBuilder {
    pub fn new() -> StringBuilder {
        StringBuilder::default()
    }

    pub fn from(s: &str) -> StringBuilder {
        StringBuilder(Rc::new(RefCell::new(s.to_string())))
    }

    pub fn append(&self, x: impl JavaDisplay) -> StringBuilder {
        self.0.borrow_mut().push_str(&x.java_string());
        self.clone()
    }

    /// `length()`, in UTF-16 units.
    pub fn length(&self) -> i32 {
        fastrsc_java::string::length(&self.0.borrow()) as i32
    }

    pub fn set_length(&self, n: i32) -> Result<()> {
        let s = text::substring(&self.0.borrow(), 0, n)?;
        *self.0.borrow_mut() = s;
        Ok(())
    }

    pub fn insert(&self, at: i32, x: impl JavaDisplay) -> Result<StringBuilder> {
        let s = self.0.borrow().clone();
        let head = text::substring(&s, 0, at)?;
        let tail = text::substring_from(&s, at)?;
        *self.0.borrow_mut() = format!("{head}{}{tail}", x.java_string());
        Ok(self.clone())
    }

    pub fn substring(&self, from: i32, to: i32) -> Result<String> {
        text::substring(&self.0.borrow(), from, to)
    }
}

impl JavaDisplay for StringBuilder {
    fn java_string(&self) -> String {
        self.0.borrow().clone()
    }
}

impl<T: Clone + 'static> Arr<Option<T>> {
    /// A copy whose elements are never `null`: a `NullPointerException` where one is, as where Java would use it.
    pub fn present(&self) -> Result<Arr<T>> {
        Ok(Arr::from_vec(self.to_vec().into_iter().map(|x| nn(&x)).collect::<Result<Vec<T>>>()?))
    }
}

/// A string the facade takes that Java allows to be null: a literal as it is, or what a plugin holds.
pub trait NullableStr {
    fn get(&self) -> Option<&str>;
}

impl NullableStr for &str {
    fn get(&self) -> Option<&str> {
        Some(self)
    }
}

impl NullableStr for String {
    fn get(&self) -> Option<&str> {
        Some(self)
    }
}

impl NullableStr for Option<String> {
    fn get(&self) -> Option<&str> {
        self.as_deref()
    }
}

/// `String[]` from a constant's `&[&str]`.
pub fn str_arr(items: &[&str]) -> Arr<String> {
    Arr::from_vec(items.iter().map(|s| s.to_string()).collect())
}

/// A `?` inside a `try` block written as a labelled block: the fault breaks out to the handlers.
#[macro_export]
macro_rules! tri {
    ($label:lifetime, $e:expr) => {
        match $e {
            Ok(v) => v,
            Err(f) => break $label Err(f),
        }
    };
}

/// `java.util.stream` over a `Vec`: each step runs to its end before the next, which no plugin's stream can tell
/// from Java's element-at-a-time order unless a lambda has effects.
pub mod stream {
    use crate::fault::Result;

    pub fn map<T, U>(items: Vec<T>, mut f: impl FnMut(T) -> Result<U>) -> Result<Vec<U>> {
        items.into_iter().map(&mut f).collect()
    }

    pub fn filter<T: Clone>(items: Vec<T>, mut f: impl FnMut(T) -> Result<bool>) -> Result<Vec<T>> {
        let mut kept = Vec::new();
        for x in items {
            if f(x.clone())? {
                kept.push(x);
            }
        }
        Ok(kept)
    }

    /// `anyMatch`: stops at the first match, as Java's does.
    pub fn any_match<T>(items: Vec<T>, mut f: impl FnMut(T) -> Result<bool>) -> Result<bool> {
        for x in items {
            if f(x)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn for_each<T>(items: Vec<T>, mut f: impl FnMut(T) -> Result<()>) -> Result<()> {
        for x in items {
            f(x)?;
        }
        Ok(())
    }
}

/// `java.lang.String`'s methods over `str`, indexed in UTF-16 units as Java's are.
pub mod text {
    use crate::fault::{Fault, Result, Throwable};

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn bounds(from: i32, to: i32, len: usize) -> Result<(usize, usize)> {
        if from < 0 || to < from || to as usize > len {
            return Err(Fault::with(
                Throwable::StringIndexOutOfBoundsException,
                format!("begin {from}, end {to}, length {len}"),
            ));
        }
        Ok((from as usize, to as usize))
    }

    pub fn length(s: &str) -> i32 {
        fastrsc_java::string::length(s) as i32
    }

    pub fn substring(s: &str, from: i32, to: i32) -> Result<String> {
        let u = units(s);
        let (a, b) = bounds(from, to, u.len())?;
        Ok(String::from_utf16_lossy(&u[a..b]))
    }

    pub fn substring_from(s: &str, from: i32) -> Result<String> {
        substring(s, from, length(s))
    }

    pub fn char_at(s: &str, i: i32) -> Result<char> {
        let u = units(s);
        if i < 0 || i as usize >= u.len() {
            return Err(Fault::with(
                Throwable::StringIndexOutOfBoundsException,
                format!("index {i}, length {}", u.len()),
            ));
        }
        Ok(char::from_u32(u[i as usize] as u32).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    /// `toCharArray`: the string's UTF-16 units, as `char_at` gives them.
    pub fn to_char_array(s: &str) -> crate::lang::Arr<char> {
        crate::lang::Arr::from_vec(
            units(s).into_iter().map(|u| char::from_u32(u as u32).unwrap_or(char::REPLACEMENT_CHARACTER)).collect(),
        )
    }

    fn find(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
        if needle.is_empty() {
            return (from <= hay.len()).then_some(from);
        }
        (from..hay.len().saturating_sub(needle.len() - 1)).find(|&i| hay[i..i + needle.len()] == *needle)
    }

    pub fn index_of(s: &str, needle: &str) -> i32 {
        find(&units(s), &units(needle), 0).map_or(-1, |i| i as i32)
    }

    pub fn index_of_from(s: &str, needle: &str, from: i32) -> i32 {
        find(&units(s), &units(needle), from.max(0) as usize).map_or(-1, |i| i as i32)
    }

    pub fn index_of_char(s: &str, c: char) -> i32 {
        index_of(s, c.encode_utf8(&mut [0; 4]))
    }

    pub fn last_index_of(s: &str, needle: &str) -> i32 {
        let (hay, needle) = (units(s), units(needle));
        if needle.len() > hay.len() {
            return -1;
        }
        (0..=hay.len() - needle.len()).rev().find(|&i| hay[i..i + needle.len()] == *needle).map_or(-1, |i| i as i32)
    }

    pub fn parse_int(s: &str) -> Result<i32> {
        Ok(fastrsc_java::number::parse_int(s, 10)?)
    }

    pub fn parse_long(s: &str) -> Result<i64> {
        Ok(fastrsc_java::number::parse_long(s, 10)?)
    }

    /// What `java.util.regex` throws. A `PatternSyntaxException` is the `IllegalArgumentException` it extends.
    fn regex(e: fastrsc_java::regex::Error) -> Fault {
        use fastrsc_java::regex::Error as E;
        match e {
            E::Syntax(e) => Fault::with(Throwable::IllegalArgumentException, e.to_string()),
            E::IllegalArgument(m) => Fault::with(Throwable::IllegalArgumentException, m),
            E::IndexOutOfBounds(m) => Fault::with(Throwable::IndexOutOfBoundsException, m),
            E::StackOverflow => Fault::with(Throwable::StackOverflowError, "the match nests too deep"),
            E::LoneSurrogate => Fault::not_built("a string that holds half of a code point outside the BMP"),
        }
    }

    /// `String.replaceAll`.
    pub fn replace_all(s: &str, pattern: &str, with: &str) -> Result<String> {
        fastrsc_java::regex::replace_all(s, pattern, with).map_err(regex)
    }

    /// `String.replaceFirst`.
    pub fn replace_first(s: &str, pattern: &str, with: &str) -> Result<String> {
        fastrsc_java::regex::replace_first(s, pattern, with).map_err(regex)
    }

    /// `String.split(regex)`: trailing empty strings dropped.
    pub fn split(s: &str, pattern: &str) -> Result<crate::lang::Arr<String>> {
        let parts = fastrsc_java::regex::split(s, pattern, 0).map_err(regex)?;
        Ok(crate::lang::Arr::from_vec(parts.into_iter().map(str::to_string).collect()))
    }

    /// `String.matches`.
    pub fn matches(s: &str, pattern: &str) -> Result<bool> {
        fastrsc_java::regex::matches(s, pattern).map_err(regex)
    }

    /// `String.format`.
    pub fn format(format: &str, args: &[fastrsc_java::format::Arg<'_>]) -> Result<String> {
        fastrsc_java::format::format(format, args)
            .map_err(|e| Fault::with(Throwable::IllegalFormatException, e.to_string()))
    }
}

/// Java's integer arithmetic where it can throw.
pub mod num {
    use crate::fault::Result;

    /// `a / b` on ints.
    pub fn idiv(a: i32, b: i32) -> Result<i32> {
        Ok(fastrsc_java::number::idiv(a, b)?)
    }

    /// `a % b` on ints.
    pub fn irem(a: i32, b: i32) -> Result<i32> {
        Ok(fastrsc_java::number::irem(a, b)?)
    }

    /// `a / b` on longs.
    pub fn ldiv(a: i64, b: i64) -> Result<i64> {
        Ok(fastrsc_java::number::ldiv(a, b)?)
    }

    /// `a % b` on longs.
    pub fn lrem(a: i64, b: i64) -> Result<i64> {
        Ok(fastrsc_java::number::lrem(a, b)?)
    }
}

#[cfg(test)]
mod tests {
    use super::text;
    use crate::fault::Throwable;

    #[test]
    fn strings_take_regular_expressions() {
        assert_eq!(text::replace_all("a1b22c", "[0-9]+", "-").unwrap(), "a-b-c");
        assert_eq!(text::replace_all("a.b", "\\.", "$0$0").unwrap(), "a..b");
        assert_eq!(text::replace_first("a1b22c", "[0-9]+", "").unwrap(), "ab22c");
        assert_eq!(text::split("a, b,c,,", ",\\s*").unwrap().to_vec(), ["a", "b", "c"]);
        assert_eq!(text::split("", ",").unwrap().to_vec(), [""]);
        assert!(text::matches("abc12", "[a-z]+\\d*").unwrap());
        assert_eq!(text::replace_all("a", "(", "").unwrap_err().kind, Throwable::IllegalArgumentException);
    }
}

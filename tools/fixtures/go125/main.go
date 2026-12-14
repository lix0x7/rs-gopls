package main

import (
	"iter"
	"os"
	"reflect"
	"sync"
)

type Box[T any] struct{ Value T }
type Alias[T any] = Box[T]
type User struct{ Name string }

func main() {
	var wg sync.WaitGroup
	wg.Go(func() {})
	wg.Wait()
	x, ok := reflect.TypeAssert[Alias[User]](reflect.ValueOf(Alias[User]{}))
	if ok {
		println(x.Value.Name)
	}
	root, err := os.OpenRoot(".")
	if err == nil {
		defer root.Close()
		_ = root.MkdirAll("abc", 0755)
	}
}
func users(seq iter.Seq2[int, User]) {
	for _, u := range seq {
		println(u.Name)
	}
}

type Continue = bool
type Yield func(User) Continue
type Walk func(Yield)

func visit(seq iter.Seq[User], walk Walk, pairs iter.Seq2[User, Box[User]]) {
	for item := range seq {
		println(item.Name)
	}
	for candidate := range walk {
		println(candidate.Name)
	}
	for key, val := range pairs {
		println(key.Name, val.Value.Name)
	}
	for direct := range func(yield func(User) bool) { yield(User{}) } {
		println(direct.Name)
	}
}

type Holder[T any] struct{ Entry T }

func (h *Holder[T]) Read() T {
	return h.Entry
}

func (h Holder[T]) Shadow() string {
	if h := struct{ Entry string }{}; h.Entry != "" {
		return h.Entry
	}
	return ""
}

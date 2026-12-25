# Stands for the classes of exceptions the user chose: `issubclass(thrown, it)` is
# whether `thrown` is one of them or extends one. `CHOSEN` is replaced by their
# names, and debugpy evaluates the whole of this where it takes the name of a class.
#
# A class is known by its name, once it is thrown. debugpy would import the module
# of one it is given by name, before the program runs: its code would run twice, and
# a module it does not find there is passed over without a word.
(
    lambda chosen, sys, stem_of: type(
        "ByName",
        (type,),
        {
            "__subclasscheck__": lambda _, thrown: any(
                (lambda module, name: any(
                    # A project's folder may be above the one modules are looked for
                    # in (`src.shop.orders`) or below it (`orders`).
                    ("." + full).endswith("." + module + "." + name)
                    or (module != "builtins" and "." in full and (module + "." + name).endswith("." + full))
                    # A module also has what it imports: `json.JSONDecodeError`.
                    or getattr(sys.modules.get(full.rpartition(".")[0]), "__dict__", {}).get(full.rpartition(".")[2]) is class_
                    for full in chosen
                ))(
                    # The file that was run has a name that says nothing.
                    stem_of(getattr(sys.modules.get("__main__"), "__file__", None) or "") if class_.__module__ == "__main__" else class_.__module__,
                    class_.__qualname__,
                )
                for class_ in thrown.__mro__
            )
        },
    )("Chosen", (), {})
)(
    CHOSEN,
    __import__("sys"),
    lambda path: __import__("os").path.splitext(__import__("os").path.basename(path))[0],
)

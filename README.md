# LargeGo

Experimenting with [chumsky](https://github.com/zesterer/chumsky), parser combinator library.

## Features

### Built-in types

str

bool

array

map

optional

result

float32

float64

int8-int64

uint8-uint64



### Structs

```
struct AbcStruct {
  some_field int,
  field1 field2 str,
  optional_field str?,
  result_field str ? SomeErrorEnum
  array_field [int],
  array_field2 [int; 5],
  map_field map{str, int},
}
```

### Enums

```
enum SomeErrorEnum {
  Error1,
  Error2(string),
  Error3 {
    name string,
    location int,
    range int
  }
}
```
### Interface

```
interface SomeInterface {
	method1(par_a, par_b uint8) int?,
	method2(par_a, par_b uint8)
}

```

### Function

```
fn some_function() int? {
  return 5;
}
  
```

### Defining variable


```
a := 5;
a : int = 5;
a : str? = "";
```

### Struct instance

```
a := SomeStruct : {
  field = 5;
}; 
  
```

### Enum instance

```
a := SomeEnum.Error1; 
a := SomeEnum.Error2(""); 
a := SomeEnum.Error3 : {
  name = "";
  location = 0;
  range = 5;
}; 
  
```

### Pattern matching

```

a := SomeEnum.Error1; 

match (a) {
  (Error1) => {
    
  },
  (Error2(__)) => {
    
  },
  (Error3 { name, location, __}) => {
    
  },
  
}
  
```

### If else statements

```
a := 5;

if a == 5 {
  
}
elif a == 10 {
  
}
else {
  
}
```


### Handle optional or result variable

```
a.some_optional_field ?;
// or
a.some_optional_field ? 5;
// or
a.some_optional_field ? {
  a.some_optional_field = 5;
};
// a.some_optional_field is now int
  
```



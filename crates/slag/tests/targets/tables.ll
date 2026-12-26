target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.ResBind = type { i32, i32, i32, i8 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }

@bones.0 = internal unnamed_addr constant [6 x half] [half 0xH3800, half 0xH3400, half 0xH3400, half 0xH3C00, half 0xH0000, half 0xH0000], align 2
@bones.1 = internal unnamed_addr constant [2 x i32] [i32 1, i32 0], align 4
@bones.2 = internal unnamed_addr constant [6 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 4.000000e+00, float 5.000000e+00, float 6.000000e+00], align 4
@scales = internal unnamed_addr constant [3 x float] [float 1.000000e+00, float 2.000000e+00, float 4.000000e+00], align 4
@kernel = internal unnamed_addr constant [6 x float] [float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00], align 4
@steps = internal unnamed_addr constant [8 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 4.000000e+00, float 5.000000e+00, float 6.000000e+00, float 7.000000e+00, float 8.000000e+00], align 4
@steep = internal unnamed_addr constant [4 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 4.000000e+00], align 4
@falloff = internal unnamed_addr constant [6 x float] [float 1.000000e+00, float 2.000000e+00, float 4.000000e+00, float 1.000000e+00, float 3.000000e+00, float 4.000000e+00], align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.createHandleFromBinding(i32, %dx.types.ResBind, i32, i1) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #1

define void @search() {
  %1 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 1 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %1, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %3 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %4 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %5 = icmp eq i32 %3, 0
  %6 = select i1 %5, i32 0, i32 1
  br label %7

; <label>:7                                       ; preds = %26, %0
  %8 = phi i32 [ 0, %0 ], [ %27, %26 ]
  %9 = phi i32 [ 0, %0 ], [ 1, %26 ]
  %10 = icmp ult i32 %8, %4
  br i1 %10, label %26, label %11

; <label>:11                                      ; preds = %7
  %12 = icmp eq i32 %4, 1
  %13 = select i1 %12, i32 1, i32 0
  %14 = urem i32 %3, 2
  %15 = mul i32 8, %3
  %16 = urem i32 %4, 3
  %17 = mul i32 %14, 3
  %18 = add i32 %17, %16
  %19 = getelementptr [6 x half], [6 x half]* @bones.0, i32 0, i32 %18
  %20 = load half, half* %19, align 2
  %21 = fpext half %20 to float
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %15, i32 0, float %21, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %22 = add i32 %15, 1
  %23 = getelementptr [2 x i32], [2 x i32]* @bones.1, i32 0, i32 %14
  %24 = load i32, i32* %23, align 4
  %25 = icmp ne i32 %24, 0
  br i1 %25, label %28, label %35

; <label>:26                                      ; preds = %7
  %27 = add i32 %8, 1
  br label %7

; <label>:28                                      ; preds = %11
  %29 = urem i32 %4, 2
  %30 = urem i32 %3, 3
  %31 = mul i32 %29, 3
  %32 = add i32 %31, %30
  %33 = getelementptr [6 x float], [6 x float]* @bones.2, i32 0, i32 %32
  %34 = load float, float* %33, align 4
  br label %38

; <label>:35                                      ; preds = %11
  %36 = getelementptr [3 x float], [3 x float]* @scales, i32 0, i32 %16
  %37 = load float, float* %36, align 4
  br label %38

; <label>:38                                      ; preds = %35, %28
  %39 = phi float [ %34, %28 ], [ %37, %35 ]
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %22, i32 0, float %39, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %40 = add i32 %15, 2
  %41 = add i32 %3, %4
  %42 = urem i32 %41, 3
  %43 = mul i32 %42, 2
  %44 = add i32 %43, 1
  %45 = getelementptr [6 x float], [6 x float]* @kernel, i32 0, i32 %44
  %46 = load float, float* %45, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %40, i32 0, float %46, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %47 = add i32 %15, 3
  %48 = urem i32 %4, 4
  %49 = mul i32 %6, 4
  %50 = add i32 %49, %48
  %51 = getelementptr [8 x float], [8 x float]* @steps, i32 0, i32 %50
  %52 = load float, float* %51, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %47, i32 0, float %52, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %53 = add i32 %15, 4
  %54 = urem i32 %4, 2
  %55 = mul i32 %9, 2
  %56 = add i32 %55, %54
  %57 = getelementptr [4 x float], [4 x float]* @steep, i32 0, i32 %56
  %58 = load float, float* %57, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %53, i32 0, float %58, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %59 = add i32 %15, 5
  %60 = getelementptr [2 x i32], [2 x i32]* @bones.1, i32 0, i32 %54
  %61 = load i32, i32* %60, align 4
  %62 = icmp ne i32 %61, 0
  br i1 %62, label %63, label %67

; <label>:63                                      ; preds = %38
  %64 = mul i32 %54, 3
  %65 = getelementptr [6 x float], [6 x float]* @bones.2, i32 0, i32 %64
  %66 = load float, float* %65, align 4
  br label %80

; <label>:67                                      ; preds = %38
  %68 = mul i32 %54, 3
  %69 = getelementptr [6 x half], [6 x half]* @bones.0, i32 0, i32 %68
  %70 = load half, half* %69, align 2
  %71 = add i32 %68, 1
  %72 = getelementptr [6 x half], [6 x half]* @bones.0, i32 0, i32 %71
  %73 = load half, half* %72, align 2
  %74 = fadd fast half %70, %73
  %75 = add i32 %68, 2
  %76 = getelementptr [6 x half], [6 x half]* @bones.0, i32 0, i32 %75
  %77 = load half, half* %76, align 2
  %78 = fadd fast half %74, %77
  %79 = fpext half %78 to float
  br label %80

; <label>:80                                      ; preds = %67, %63
  %81 = phi float [ %66, %63 ], [ %79, %67 ]
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %59, i32 0, float %81, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %82 = add i32 %15, 6
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %82, i32 0, float 1.000000e+00, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %83 = add i32 %15, 7
  %84 = mul i32 %13, 3
  %85 = add i32 %84, %16
  %86 = getelementptr [6 x float], [6 x float]* @falloff, i32 0, i32 %85
  %87 = load float, float* %86, align 4
  %88 = load half, half* %19, align 2
  %89 = fpext half %88 to float
  %90 = fmul fast float %87, %89
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %2, i32 %83, i32 0, float %90, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 6}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<float>"* undef, !"o", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{void ()* @search, !"search", null, !4, !9}
!9 = !{i32 0, i64 8388656, i32 4, !10}
!10 = !{i32 4, i32 1, i32 1}
